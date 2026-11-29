//! 媒体管线：照片生成 full/thumb/preview 三份 WebP；
//! 视频/音频由 ffmpeg 压缩，视频抽一帧做封面，音频用一张默认图做封面。
//!
//! 图片和音视频都可能有「原文件」：导入时可选保留，导出时可选是否带上。

use std::io::Cursor;
use std::path::Path;

use anyhow::{bail, Context, Result};
use image::{DynamicImage, ImageFormat, RgbaImage};
use sha2::{Digest, Sha256};
use webp::Encoder;

/// 导入参数。默认值偏“照片好看、体积可控”。
#[derive(Debug, Clone, Copy)]
pub struct ProcessOptions {
    /// full 的长边上限
    pub full_max: u32,
    /// thumb 的宽度上限
    pub thumb_width: u32,
    /// preview 的长边
    pub preview_max: u32,
    /// full 的 WebP 质量
    pub quality: f32,
    /// thumb 的 WebP 质量
    pub thumb_quality: f32,
    /// preview 的 WebP 质量
    pub preview_quality: f32,
    /// 是否把原始文件也存进数据库
    pub keep_original: bool,
}

impl Default for ProcessOptions {
    fn default() -> Self {
        Self {
            full_max: 2560,
            thumb_width: 800,
            preview_max: 32,
            quality: 82.0,
            thumb_quality: 78.0,
            preview_quality: 40.0,
            keep_original: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ProcessedImage {
    pub hash: String,
    /// image | video | audio
    pub kind: String,
    /// full 的 MIME：image/webp、video/mp4、audio/mp4
    pub mime: String,
    pub width: u32,
    pub height: u32,
    pub full: Vec<u8>,
    pub thumb: Vec<u8>,
    pub preview: Vec<u8>,
    pub color: String,
    pub original: Option<Vec<u8>>,
    pub original_mime: Option<String>,
    pub duration: Option<f64>,
}

pub fn is_image_path(path: &Path) -> bool {
    let ext = extension(path);
    matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp")
}

pub fn is_home_image_path(path: &Path) -> bool {
    is_image_path(path)
}

pub fn is_media_path(path: &Path) -> bool {
    matches!(
        extension(path).as_str(),
        "jpg"
            | "jpeg"
            | "png"
            | "webp"
            | "heic"
            | "heif"
            | "avif"
            | "mp4"
            | "m4v"
            | "mov"
            | "webm"
            | "mkv"
            | "avi"
            | "mp3"
            | "m4a"
            | "aac"
            | "wav"
            | "flac"
            | "ogg"
            | "opus"
    )
}

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

/// 处理一张普通照片（字节形式）。Momo 导入、demo 和测试都走这里。
pub fn process_image(bytes: &[u8], options: &ProcessOptions) -> Result<ProcessedImage> {
    let format = image::guess_format(bytes).with_context(|| "无法识别图片格式")?;
    let supported = matches!(
        format,
        ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP
    );
    if !supported {
        bail!("这个格式需要按文件处理（HEIC / AVIF 请通过导入功能）");
    }

    let orientation = read_orientation(bytes);
    let decoded = image::load_from_memory(bytes).with_context(|| "图片解码失败")?;
    let oriented = apply_orientation(decoded, orientation);
    let original = options.keep_original.then(|| bytes.to_vec());
    let original_mime = format_to_mime(format).map(str::to_string);
    let preserve = (format == ImageFormat::WebP && orientation == 1).then(|| bytes.to_vec());
    image_from_dynamic(oriented, preserve, original, original_mime, options)
}

/// 按文件导入：支持 JPG/PNG/WebP/HEIC/AVIF 和常见视频、音频。
pub fn process_media(path: &Path, options: &ProcessOptions) -> Result<ProcessedImage> {
    let ext = extension(path);
    match ext.as_str() {
        "jpg" | "jpeg" | "png" | "webp" => {
            let bytes = std::fs::read(path).context("读取图片失败")?;
            process_image(&bytes, options)
        }
        "heic" | "heif" | "avif" => {
            let original = if options.keep_original {
                Some(std::fs::read(path).context("读取图片失败")?)
            } else {
                None
            };
            let decoded = crate::media::decode_image(path)?;
            let image = image::load_from_memory(&decoded).context("HEIC/AVIF 解码失败")?;
            let oriented = apply_orientation(image, 0);
            let mime = mime_for_extension(&ext);
            image_from_dynamic(oriented, None, original, Some(mime.to_string()), options)
        }
        "mp4" | "m4v" | "mov" | "webm" | "mkv" | "avi" => {
            crate::media::process_video(path, options)
        }
        "mp3" | "m4a" | "aac" | "wav" | "flac" | "ogg" | "opus" => {
            crate::media::process_audio(path, options)
        }
        _ => bail!("暂不支持这个文件类型：{ext}"),
    }
}

fn image_from_dynamic(
    image: DynamicImage,
    preserve_webp: Option<Vec<u8>>,
    original: Option<Vec<u8>>,
    original_mime: Option<String>,
    options: &ProcessOptions,
) -> Result<ProcessedImage> {
    let preserve = preserve_webp.filter(|_| {
        image.width().max(image.height()) <= options.full_max
    });
    let (full_image, full_bytes) = if let Some(bytes) = preserve {
        // 已经是符合尺寸的 WebP：保留原始字节，避免二次压缩
        (image, bytes)
    } else {
        let resized = resize_to_max(&image, options.full_max);
        let encoded = encode_webp(&resized, options.quality)?;
        (resized, encoded)
    };

    let thumb_image = resize_to_width(&full_image, options.thumb_width);
    let thumb = encode_webp(&thumb_image, options.thumb_quality)?;
    let preview_image = resize_to_max(&full_image, options.preview_max.max(8));
    let preview = encode_webp(&preview_image, options.preview_quality)?;
    let color = average_color(&preview_image);

    Ok(finalize(
        full_bytes,
        "image",
        "image/webp",
        full_image.width(),
        full_image.height(),
        thumb,
        preview,
        color,
        original,
        original_mime,
        None,
    ))
}

/// 视频/音频：full 是压缩后的媒体字节，thumb/preview 来自封面帧。
pub(crate) fn media_from_poster(
    full: Vec<u8>,
    kind: &str,
    mime: &str,
    poster: DynamicImage,
    original: Option<Vec<u8>>,
    original_mime: Option<String>,
    duration: Option<f64>,
    options: &ProcessOptions,
) -> Result<ProcessedImage> {
    let thumb_image = resize_to_width(&poster, options.thumb_width);
    let thumb = encode_webp(&thumb_image, options.thumb_quality)?;
    let preview_image = resize_to_max(&poster, options.preview_max.max(8));
    let preview = encode_webp(&preview_image, options.preview_quality)?;
    let color = average_color(&preview_image);
    Ok(finalize(
        full,
        kind,
        mime,
        poster.width(),
        poster.height(),
        thumb,
        preview,
        color,
        original,
        original_mime,
        duration,
    ))
}

fn finalize(
    full: Vec<u8>,
    kind: &str,
    mime: &str,
    width: u32,
    height: u32,
    thumb: Vec<u8>,
    preview: Vec<u8>,
    color: String,
    original: Option<Vec<u8>>,
    original_mime: Option<String>,
    duration: Option<f64>,
) -> ProcessedImage {
    let hash = hex::encode(Sha256::digest(&full));
    ProcessedImage {
        hash,
        kind: kind.to_string(),
        mime: mime.to_string(),
        width,
        height,
        full,
        thumb,
        preview,
        color,
        original,
        original_mime,
        duration,
    }
}

pub(crate) fn default_audio_poster() -> DynamicImage {
    let size = 800u32;
    let mut image = RgbaImage::new(size, size);
    for y in 0..size {
        let ratio = y as f32 / (size - 1) as f32;
        for x in 0..size {
            let wave = ((x as f32 / size as f32) * 0.03).sin() * 12.0;
            let r = (214.0 * (1.0 - ratio) + 130.0 * ratio + wave).clamp(0.0, 255.0) as u8;
            let g = (190.0 * (1.0 - ratio) + 150.0 * ratio + wave).clamp(0.0, 255.0) as u8;
            let b = (178.0 * (1.0 - ratio) + 190.0 * ratio + wave).clamp(0.0, 255.0) as u8;
            image.put_pixel(x, y, image::Rgba([r, g, b, 255]));
        }
    }
    DynamicImage::ImageRgba8(image)
}

fn read_orientation(bytes: &[u8]) -> u32 {
    let mut cursor = Cursor::new(bytes);
    let Ok(exif) = exif::Reader::new().read_from_container(&mut cursor) else {
        return 1;
    };
    exif.get_field(exif::Tag::Orientation, exif::In::PRIMARY)
        .and_then(|field| field.value.get_uint(0))
        .unwrap_or(1)
}

/// EXIF 1-8 的摆正规则。
fn apply_orientation(image: DynamicImage, orientation: u32) -> DynamicImage {
    match orientation {
        2 => image.fliph(),
        3 => image.rotate180(),
        4 => image.flipv(),
        5 => image.rotate90().fliph(),
        6 => image.rotate90(),
        7 => image.rotate270().fliph(),
        8 => image.rotate270(),
        _ => image,
    }
}

fn resize_to_max(image: &DynamicImage, max_edge: u32) -> DynamicImage {
    let (width, height) = (image.width(), image.height());
    if width.max(height) <= max_edge {
        return image.clone();
    }
    let scale = max_edge as f64 / width.max(height) as f64;
    let next_width = ((width as f64 * scale).round() as u32).max(1);
    let next_height = ((height as f64 * scale).round() as u32).max(1);
    image.resize_exact(next_width, next_height, image::imageops::FilterType::Lanczos3)
}

fn resize_to_width(image: &DynamicImage, max_width: u32) -> DynamicImage {
    let (width, height) = (image.width(), image.height());
    if width <= max_width {
        return image.clone();
    }
    let scale = max_width as f64 / width as f64;
    let next_width = ((width as f64 * scale).round() as u32).max(1);
    let next_height = ((height as f64 * scale).round() as u32).max(1);
    image.resize_exact(next_width, next_height, image::imageops::FilterType::Lanczos3)
}

fn encode_webp(image: &DynamicImage, quality: f32) -> Result<Vec<u8>> {
    let rgba: RgbaImage = image.to_rgba8();
    let (width, height) = rgba.dimensions();
    let encoder = Encoder::from_rgba(rgba.as_raw(), width, height);
    Ok(encoder.encode(quality.clamp(1.0, 100.0)).to_vec())
}

fn average_color(image: &DynamicImage) -> String {
    let rgba = image.to_rgba8();
    let mut red = 0u64;
    let mut green = 0u64;
    let mut blue = 0u64;
    let mut count = 0u64;
    for pixel in rgba.pixels() {
        red += pixel[0] as u64;
        green += pixel[1] as u64;
        blue += pixel[2] as u64;
        count += 1;
    }
    if count == 0 {
        return "#e8e8e8".into();
    }
    format!(
        "#{:02x}{:02x}{:02x}",
        (red / count) as u8,
        (green / count) as u8,
        (blue / count) as u8
    )
}

fn format_to_mime(format: ImageFormat) -> Option<&'static str> {
    match format {
        ImageFormat::Jpeg => Some("image/jpeg"),
        ImageFormat::Png => Some("image/png"),
        ImageFormat::WebP => Some("image/webp"),
        _ => None,
    }
}

fn mime_for_extension(ext: &str) -> &'static str {
    match ext {
        "heic" | "heif" => "image/heic",
        "avif" => "image/avif",
        _ => "application/octet-stream",
    }
}
