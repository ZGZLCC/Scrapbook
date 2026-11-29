//! Scrapbook 开发工具。
//!
//! ```text
//! cargo run -p scrapbook-cli -- import --momo <Momo 根目录> --out dev-data/test.scrapbook
//! cargo run -p scrapbook-cli -- inspect dev-data/test.scrapbook
//! cargo run -p scrapbook-cli -- export dev-data/test.scrapbook release/test.scrapbook
//! cargo run -p scrapbook-cli -- demo fixtures/demo.scrapbook
//! ```

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use scrapbook_core::db;
use scrapbook_core::images::{process_image, ProcessOptions};
use scrapbook_core::models::*;
use scrapbook_core::momo::{import_momo, MomoImportOptions};

#[derive(Parser, Debug)]
#[command(name = "scrapbook", version, about = "Scrapbook 开发工具")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// 把 Momo 的博客目录导入成 .scrapbook 数据库
    Import {
        /// Momo 仓库根目录（含 src/content/blog）
        #[arg(long)]
        momo: PathBuf,
        /// 输出数据库路径
        #[arg(long)]
        out: PathBuf,
        /// 已存在时覆盖
        #[arg(long)]
        force: bool,
        /// 图片处理线程数
        #[arg(long, default_value_t = 4)]
        threads: usize,
    },
    /// 查看数据库概要
    Inspect { db: PathBuf },
    /// 导出干净的单文件副本
    Export {
        db: PathBuf,
        out: PathBuf,
        /// 保留导入时保存的原文件
        #[arg(long)]
        include_originals: bool,
    },
    /// 生成一个只有占位图的示例数据库（可提交进仓库）
    Demo { out: PathBuf },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Import {
            momo,
            out,
            force,
            threads,
        } => run_import(momo, out, force, threads),
        Command::Inspect { db } => run_inspect(db),
        Command::Export {
            db,
            out,
            include_originals,
        } => run_export(db, out, include_originals),
        Command::Demo { out } => run_demo(out),
    }
}

fn run_import(momo: PathBuf, out: PathBuf, force: bool, threads: usize) -> Result<()> {
    if out.exists() {
        if force {
            fs::remove_file(&out).with_context(|| format!("无法覆盖 {}", out.display()))?;
        } else {
            bail!("{} 已存在，加 --force 覆盖", out.display());
        }
    }

    let mut connection = db::create_database(&out)?;
    let options = MomoImportOptions {
        momo_root: momo,
        threads,
        ..Default::default()
    };

    let mut last_album = String::new();
    let report = import_momo(&mut connection, &options, &mut |progress| {
        match progress.phase {
            ImportPhase::Scanning => eprintln!("  扫描目录…"),
            ImportPhase::Albums => {
                if progress.message != last_album {
                    last_album = progress.message.clone();
                    eprint!("\r  [{}/{}] {}", progress.current, progress.total, progress.message);
                }
            }
            ImportPhase::Home => {
                eprint!("\r  首页图 [{}/{}] {}", progress.current, progress.total, progress.message);
            }
            ImportPhase::Done => eprintln!("\n  完成：{}", progress.message),
            ImportPhase::Images => {}
        }
    })?;

    let _ = connection.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
    println!("{}", serde_json::to_string_pretty(&report)?);
    if !report.errors.is_empty() {
        eprintln!("\n有 {} 条错误，见上面的 JSON。", report.errors.len());
    }
    Ok(())
}

fn run_inspect(path: PathBuf) -> Result<()> {
    let connection = db::open_for_viewer(&path)?;
    let info = db::db_info(&connection, &path)?;
    println!("{}", serde_json::to_string_pretty(&info)?);
    let albums = db::list_albums(&connection, true)?;
    println!("\n相册（{}）:", albums.len());
    for album in albums {
        println!(
            "  {:<18} {:<18} {:>3} 张  {}{}",
            album.slug,
            album.title,
            album.ref_count,
            album.published_at,
            if album.draft { "  [草稿]" } else { "" }
        );
    }
    Ok(())
}

fn run_export(path: PathBuf, out: PathBuf, include_originals: bool) -> Result<()> {
    let connection = db::open_database(&path, db::DbMode::Studio)?;
    db::export_database(&connection, &out, include_originals)?;
    println!("已导出 {}", out.display());
    Ok(())
}

fn run_demo(out: PathBuf) -> Result<()> {
    if out.exists() {
        fs::remove_file(&out)?;
    }
    let mut connection = db::create_database(&out)?;
    let mut settings = Settings::default();
    settings.title = "示例相册".into();
    settings.subtitle = "Scrapbook Demo".into();
    settings.description = "公开仓库里的占位示例，照片是脚本生成的渐变图。".into();
    settings.hero.title = "示例相册".into();
    settings.hero.subtitle = "照片由脚本生成".into();
    db::write_settings(&connection, &settings)?;

    let options = ProcessOptions::default();
    let palettes: [([u8; 3], [u8; 3]); 6] = [
        ([248, 201, 168], [116, 154, 186]),
        ([214, 228, 208], [112, 139, 121]),
        ([222, 200, 228], [131, 149, 188]),
        ([245, 219, 174], [130, 167, 158]),
        ([198, 218, 231], [154, 132, 127]),
        ([232, 197, 197], [124, 139, 166]),
    ];

    for album_index in 0..6 {
        let slug = format!("demo-{:02}", album_index + 1);
        let title = format!("示例相册 {}", album_index + 1);
        let published_at = format!("2025-{:02}-{:02}", (album_index % 12) + 1, 8 + album_index);
        let mut photos = Vec::new();
        let mut ok_images = Vec::new();
        let mut body = format!("# {title}\n\n这是 Scrapbook 的示例正文。照片由脚本生成，仅用于演示排版。\n\n");

        for photo_index in 0..6 {
            let palette_index = (album_index * 6 + photo_index) % palettes.len();
            let (top, bottom) = palettes[palette_index];
            let image = gradient_image(1200, 800, top, bottom, album_index * 7 + photo_index);
            let filename = format!("demo-{:03}.webp", photo_index + 1);
            let processed = process_image(&png_bytes(&image)?, &options)?;
            photos.push(NewPhoto {
                filename: filename.clone(),
                blob_hash: processed.hash.clone(),
            });
            ok_images.push(processed);
            if photo_index == 0 || photo_index == 3 {
                body.push_str(":::collage{columns=3}\n");
            }
            body.push_str(&format!("![示例照片 {photo_index}](./{filename})\n\n"));
            if photo_index == 2 || photo_index == 5 {
                body.push_str(":::\n\n");
            }
        }

        let tx = connection.transaction()?;
        for image in &ok_images {
            db::insert_blob(&tx, image)?;
        }
        tx.commit()?;

        let draft = AlbumDraft {
            slug,
            title,
            published_at,
            description: "示例数据".into(),
            body,
            draft: false,
            pin_top: 0,
            cover_name: photos[0].filename.clone(),
            legacy_slug: String::new(),
            extra_json: "{}".into(),
        };
        db::insert_album_with_photos(&mut connection, &draft, &photos)?;
    }

    for index in 0..6 {
        let (top, bottom) = palettes[index % palettes.len()];
        let image = gradient_image(1600, 1000, top, bottom, index * 13 + 3);
        let processed = process_image(&png_bytes(&image)?, &options)?;
        db::add_home_photo(
            &mut connection,
            &format!("home-{:02}.webp", index + 1),
            &processed,
        )?;
    }

    let _ = connection.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
    println!("已生成示例数据库 {}", out.display());
    Ok(())
}

fn png_bytes(image: &RgbaImage) -> Result<Vec<u8>> {
    let mut cursor = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image.clone())
        .write_to(&mut cursor, ImageFormat::Png)
        .context("生成示例 PNG 失败")?;
    Ok(cursor.into_inner())
}

fn gradient_image(
    width: u32,
    height: u32,
    top: [u8; 3],
    bottom: [u8; 3],
    seed: usize,
) -> RgbaImage {
    let mut image = RgbaImage::new(width, height);
    let phase = seed as f32 * 0.71;
    let sun_x = width as f32 * (0.22 + 0.56 * (0.5 + 0.5 * phase.sin()));
    let sun_y = height as f32 * (0.28 + 0.12 * (0.5 + 0.5 * (phase * 1.7).cos()));
    let radius = height as f32 * 0.24;
    let horizon = height as f32 * (0.58 + 0.06 * (phase * 0.9).sin());

    for y in 0..height {
        let t = y as f32 / (height.max(1) - 1) as f32;
        for x in 0..width {
            let mut r = top[0] as f32 * (1.0 - t) + bottom[0] as f32 * t;
            let mut g = top[1] as f32 * (1.0 - t) + bottom[1] as f32 * t;
            let mut b = top[2] as f32 * (1.0 - t) + bottom[2] as f32 * t;

            // 一轮低饱和的太阳
            let dx = x as f32 - sun_x;
            let dy = y as f32 - sun_y;
            let distance = (dx * dx + dy * dy).sqrt();
            let glow = (1.0 - distance / radius).clamp(0.0, 1.0).powf(1.8);
            r += glow * 58.0;
            g += glow * 46.0;
            b += glow * 26.0;

            // 地平线
            if (y as f32 - horizon).abs() < 1.2 {
                r *= 0.82;
                g *= 0.82;
                b *= 0.82;
            }

            // 暗角
            let vx = x as f32 / width as f32 - 0.5;
            let vy = y as f32 / height as f32 - 0.5;
            let vignette = 1.0 - (vx * vx + vy * vy).sqrt() * 0.22;
            r *= vignette;
            g *= vignette;
            b *= vignette;

            image.put_pixel(
                x,
                y,
                Rgba([
                    r.clamp(0.0, 255.0) as u8,
                    g.clamp(0.0, 255.0) as u8,
                    b.clamp(0.0, 255.0) as u8,
                    255,
                ]),
            );
        }
    }
    image
}

#[allow(dead_code)]
fn ensure_parent(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    Ok(())
}
