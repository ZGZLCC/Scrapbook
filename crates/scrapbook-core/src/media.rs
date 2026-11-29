//! 音视频与 HEIC/AVIF：通过系统 ffmpeg 压缩、抽封面、解码。
//!
//! Studio 安装包里不内置 ffmpeg；开发机和大多数视频工作者机器上已经有了。
//! 找不到时给出明确错误，不会静默丢文件。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{bail, Context, Result};
use image::DynamicImage;

use crate::images::{default_audio_poster, media_from_poster, ProcessOptions, ProcessedImage};

fn ffmpeg() -> String {
    if let Ok(value) = std::env::var("SCRAPBOOK_FFMPEG") {
        return value;
    }
    for candidate in ["/opt/homebrew/bin/ffmpeg", "/usr/local/bin/ffmpeg"] {
        if Path::new(candidate).is_file() {
            return candidate.to_string();
        }
    }
    "ffmpeg".to_string()
}

fn temp_path(extension: &str) -> PathBuf {    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_millis())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "scrapbook-media-{}-{stamp}.{extension}",
        std::process::id()
    ))
}

fn run(mut command: Command, label: &str) -> Result<Vec<u8>> {
    let output = command
        .output()
        .with_context(|| format!("无法启动 {label}（内置 ffmpeg 丢失，或系统 PATH 里没有 ffmpeg）"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("{label} 失败：{}", stderr.trim());
    }
    Ok(output.stdout)
}

/// 用 ffmpeg 把 HEIC/AVIF 解成 PNG 字节；macOS 上 ffmpeg 缺 HEIC 时退回 sips。
pub fn decode_image(path: &Path) -> Result<Vec<u8>> {
    let mut command = Command::new(ffmpeg());
    command
        .args(["-hide_banner", "-loglevel", "error", "-i"])
        .arg(path)
        .args([
            "-frames:v",
            "1",
            "-f",
            "image2pipe",
            "-vcodec",
            "png",
            "pipe:1",
        ]);
    let ffmpeg_result = run(command, "ffmpeg 解码 HEIC/AVIF");
    if let Ok(output) = &ffmpeg_result {
        if !output.is_empty() {
            return Ok(output.clone());
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Ok(output) = sips_decode(path) {
            return Ok(output);
        }
    }

    match ffmpeg_result {
        Ok(_) => bail!("ffmpeg 没有解出图片（HEIC/AVIF 支持可能缺失）"),
        Err(error) => Err(error),
    }
}

#[cfg(target_os = "macos")]
fn sips_decode(path: &Path) -> Result<Vec<u8>> {
    let output = temp_path("png");
    let status = Command::new("sips")
        .args(["-s", "format", "png"])
        .arg(path)
        .arg("--out")
        .arg(&output)
        .output()
        .with_context(|| "无法启动 sips")?;
    let result = if status.status.success() && output.is_file() {
        fs::read(&output).with_context(|| "读取 sips 输出失败")
    } else {
        bail!("sips 解码失败")
    };
    let _ = fs::remove_file(&output);
    result
}

fn poster_frame(path: &Path) -> Result<DynamicImage> {
    for seek in ["0.5", "0"] {
        let mut command = Command::new(ffmpeg());
        command
            .args(["-hide_banner", "-loglevel", "error", "-ss", seek, "-i"])
            .arg(path)
            .args([
                "-frames:v",
                "1",
                "-f",
                "image2pipe",
                "-vcodec",
                "png",
                "pipe:1",
            ]);
        if let Ok(bytes) = run(command, "ffmpeg 抽取视频封面") {
            if !bytes.is_empty() {
                if let Ok(image) = image::load_from_memory(&bytes) {
                    return Ok(image);
                }
            }
        }
    }
    bail!("无法从视频里抽取封面帧")
}

fn probe_duration(path: &Path) -> Option<f64> {
    let output = Command::new(ffmpeg())
        .args(["-hide_banner", "-i"])
        .arg(path)
        .output()
        .ok()?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    parse_duration(&stderr)
}

fn parse_duration(text: &str) -> Option<f64> {
    let marker = text.find("Duration: ")? + "Duration: ".len();
    let rest = &text[marker..];
    let end = rest.find(',')?;
    let stamp = rest[..end].trim();
    let mut parts = stamp.split(':');
    let hours: f64 = parts.next()?.parse().ok()?;
    let minutes: f64 = parts.next()?.parse().ok()?;
    let seconds: f64 = parts.next()?.parse().ok()?;
    Some(hours * 3600.0 + minutes * 60.0 + seconds)
}

pub fn process_video(path: &Path, options: &ProcessOptions) -> Result<ProcessedImage> {
    let output_path = temp_path("mp4");
    let mut command = Command::new(ffmpeg());
    command
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-i",
        ])
        .arg(path)
        .args([
            "-map",
            "0:v:0",
            "-map",
            "0:a?",
            "-vf",
            "scale='min(1920,iw)':-2",
            "-c:v",
            "libx264",
            "-preset",
            "medium",
            "-crf",
            "23",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "128k",
            "-movflags",
            "+faststart",
        ])
        .arg(&output_path);
    let result = (|| -> Result<ProcessedImage> {
        run(command, "ffmpeg 压缩视频")?;
        let full = fs::read(&output_path).context("读取压缩视频失败")?;
        let poster = poster_frame(path).unwrap_or_else(|_| default_audio_poster());
        let duration = probe_duration(path);
        let original = if options.keep_original {
            Some(fs::read(path).context("读取原视频失败")?)
        } else {
            None
        };
        let original_mime = Some(mime_for_extension(path).to_string());
        media_from_poster(
            full,
            "video",
            "video/mp4",
            poster,
            original,
            original_mime,
            duration,
            options,
        )
    })();
    let _ = fs::remove_file(&output_path);
    result
}

pub fn process_audio(path: &Path, options: &ProcessOptions) -> Result<ProcessedImage> {
    let output_path = temp_path("m4a");
    let mut command = Command::new(ffmpeg());
    command
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-i",
        ])
        .arg(path)
        .args([
            "-map",
            "0:a:0",
            "-vn",
            "-c:a",
            "aac",
            "-b:a",
            "128k",
            "-movflags",
            "+faststart",
        ])
        .arg(&output_path);
    let result = (|| -> Result<ProcessedImage> {
        run(command, "ffmpeg 压缩音频")?;
        let full = fs::read(&output_path).context("读取压缩音频失败")?;
        let duration = probe_duration(path);
        let original = if options.keep_original {
            Some(fs::read(path).context("读取原音频失败")?)
        } else {
            None
        };
        let original_mime = Some(mime_for_extension(path).to_string());
        media_from_poster(
            full,
            "audio",
            "audio/mp4",
            default_audio_poster(),
            original,
            original_mime,
            duration,
            options,
        )
    })();
    let _ = fs::remove_file(&output_path);
    result
}

fn mime_for_extension(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "avi" => "video/x-msvideo",
        "mp3" => "audio/mpeg",
        "m4a" | "aac" => "audio/mp4",
        "wav" => "audio/wav",
        "flac" => "audio/flac",
        "ogg" | "opus" => "audio/ogg",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_duration_from_ffmpeg_banner() {
        let stderr = "Input #0, mov, from 'x.mp4':\n  Duration: 00:01:02.50, start: 0.000000, bitrate: 100 kb/s";
        let duration = parse_duration(stderr).unwrap();
        assert!((duration - 62.5).abs() < 0.001);
    }
}
