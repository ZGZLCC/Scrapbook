//! 图片管线：读入一张照片，按 EXIF 方向摆正，生成
//! full（长边 ≤ full_max 的 WebP）、thumb（列表宽度）、preview（32px 占位）三份。
//!
//! 三份都存进 SQLite，阅读器不依赖任何外部文件。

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
        }
    }
}

#[derive(Debug, Clone)]
pub struct ProcessedImage {
    pub hash: String,
    pub mime: String,
    pub width: u32,
    pub height: u32,
    pub full: Vec<u8>,
    pub thumb: Vec<u8>,
    pub preview: Vec<u8>,
    pub color: String,
}

pub fn is_image_path(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp")
}

pub fn is_home_image_path(path: &Path) -> bool {
    is_image_path(path)
}

/// 处理一张照片。成功时返回三份 WebP 与内容哈希。
pub fn process_image(bytes: &[u8], options: &ProcessOptions) -> Result<ProcessedImage> {
    let format = image::guess_format(bytes).with_context(|| "无法识别图片格式")?;
    let supported = matches!(
        format,
        ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP
    );
    if !supported {
        bail!("暂不支持该图片格式（第一版支持 JPG / PNG / WebP）");
    }

    let orientation = read_orientation(bytes);
    let decoded = image::load_from_memory(bytes).with_context(|| "图片解码失败")?;
    let oriented = apply_orientation(decoded, orientation);

    let (full_image, full_bytes) = if format == ImageFormat::WebP
        && orientation == 1
        && oriented.width().max(oriented.height()) <= options.full_max
    {
        // 已经是符合尺寸的 WebP：保留原始字节，避免二次压缩
        (oriented, bytes.to_vec())
    } else {
        let resized = resize_to_max(&oriented, options.full_max);
        let encoded = encode_webp(&resized, options.quality)?;
        (resized, encoded)
    };

    let thumb_image = resize_to_width(&full_image, options.thumb_width);
    let thumb = encode_webp(&thumb_image, options.thumb_quality)?;

    let preview_image = resize_to_max(&full_image, options.preview_max.max(8));
    let preview = encode_webp(&preview_image, options.preview_quality)?;
    let color = average_color(&preview_image);

    let hash = hex::encode(Sha256::digest(&full_bytes));

    Ok(ProcessedImage {
        hash,
        mime: "image/webp".into(),
        width: full_image.width(),
        height: full_image.height(),
        full: full_bytes,
        thumb,
        preview,
        color,
    })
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
