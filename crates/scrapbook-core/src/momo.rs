//! 把 Momo 博客目录一次性导入成 Scrapbook 数据库。
//!
//! 只在开发/测试时用（`scrapbook-cli import`）。Studio 里没有这个按钮。
//! 兼容的是 Momo 现在的目录约定：
//!
//! ```text
//! src/content/blog/<slug>/zh-cn.md   frontmatter + 正文
//! src/content/blog/<slug>/*.webp     同目录照片
//! public/home/*.webp                 首页照片
//! ```

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Context, Result};
use rayon::prelude::*;
use walkdir::WalkDir;

use crate::db;
use crate::images::{is_home_image_path, is_image_path, process_image, ProcessOptions, ProcessedImage};
use crate::models::*;

#[derive(Debug, Clone)]
pub struct MomoImportOptions {
    pub momo_root: PathBuf,
    pub image: ProcessOptions,
    pub threads: usize,
}

impl Default for MomoImportOptions {
    fn default() -> Self {
        Self {
            momo_root: PathBuf::new(),
            image: ProcessOptions::default(),
            threads: 4,
        }
    }
}

const KNOWN_FIELDS: &[&str] = &[
    "title",
    "pubDate",
    "description",
    "image",
    "draft",
    "slugId",
    "pinTop",
];

pub fn parse_frontmatter(raw: &str) -> ParsedFrontmatter {
    let text = raw.trim_start_matches('\u{feff}');
    let normalized = text.replace("\r\n", "\n");
    if !normalized.starts_with("---\n") {
        return ParsedFrontmatter {
            fields: Vec::new(),
            body: normalized.trim_start_matches('\n').to_string(),
        };
    }
    let rest = &normalized[4..];
    let Some(end) = rest.find("\n---") else {
        return ParsedFrontmatter {
            fields: Vec::new(),
            body: normalized,
        };
    };
    let head = &rest[..end];
    let mut body = &rest[end + 4..];
    body = body.strip_prefix('\n').unwrap_or(body);

    let mut fields = Vec::new();
    for line in head.lines() {
        let Some(colon) = line.find(':') else {
            continue;
        };
        let key = line[..colon].trim();
        if key.is_empty() || key.starts_with('#') {
            continue;
        }
        let value = line[colon + 1..].trim();
        let value = strip_quotes(value);
        fields.push((key.to_string(), value.to_string()));
    }

    ParsedFrontmatter {
        fields,
        body: body.to_string(),
    }
}

fn strip_quotes(value: &str) -> &str {
    if value.len() >= 2 {
        let first = value.as_bytes()[0];
        let last = value.as_bytes()[value.len() - 1];
        if (first == b'\'' && last == b'\'') || (first == b'"' && last == b'"') {
            return &value[1..value.len() - 1];
        }
    }
    value
}

pub fn resolve_roots(momo_root: &Path) -> Result<(PathBuf, Option<PathBuf>)> {
    let blog = if momo_root.join("src").join("content").join("blog").is_dir() {
        momo_root.join("src").join("content").join("blog")
    } else if momo_root.join("blog").is_dir() {
        momo_root.join("blog")
    } else {
        anyhow::bail!(
            "在 {} 下找不到 src/content/blog（请传 Momo 仓库根目录）",
            momo_root.display()
        );
    };
    let home = if momo_root.join("public").join("home").is_dir() {
        Some(momo_root.join("public").join("home"))
    } else if momo_root.join("home").is_dir() {
        Some(momo_root.join("home"))
    } else {
        None
    };
    Ok((blog, home))
}

pub fn import_momo(
    conn: &mut rusqlite::Connection,
    options: &MomoImportOptions,
    progress: &mut dyn FnMut(ImportProgress),
) -> Result<ImportReport> {
    let started = Instant::now();
    let mut report = ImportReport::default();
    let (blog, home) = resolve_roots(&options.momo_root)?;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(options.threads.max(1))
        .build()
        .context("创建图片处理线程池失败")?;

    progress(ImportProgress {
        phase: ImportPhase::Scanning,
        message: "扫描 Momo 目录".into(),
        current: 0,
        total: 0,
    });

    let mut albums: Vec<(String, PathBuf, PathBuf)> = Vec::new();
    for entry in WalkDir::new(&blog).max_depth(8).into_iter().filter_map(Result::ok) {
        if !entry.file_type().is_file() {
            continue;
        }
        if entry.file_name() != "zh-cn.md" {
            continue;
        }
        let Some(dir) = entry.path().parent() else {
            continue;
        };
        let rel = dir.strip_prefix(&blog).with_context(|| "页面路径异常")?;
        let slug = rel.to_string_lossy().replace('\\', "/");
        if slug.split('/').any(|part| part.starts_with('_') || part.starts_with('.')) {
            report.skipped.push(slug);
            continue;
        }
        albums.push((slug, dir.to_path_buf(), entry.path().to_path_buf()));
    }
    albums.sort_by(|a, b| a.0.cmp(&b.0));

    let total_albums = albums.len() as u64;
    for (index, (slug, dir, markdown)) in albums.iter().enumerate() {
        progress(ImportProgress {
            phase: ImportPhase::Albums,
            message: format!("{slug}"),
            current: index as u64 + 1,
            total: total_albums,
        });

        let raw = match fs::read_to_string(markdown) {
            Ok(value) => value,
            Err(error) => {
                report.errors.push(format!("{slug}: 读取 md 失败：{error}"));
                continue;
            }
        };
        let parsed = parse_frontmatter(&raw);
        let title = parsed.get("title").unwrap_or(slug).trim().to_string();
        let published_at = parsed
            .get("pubDate")
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| guess_date(slug));
        let description = parsed.get("description").unwrap_or("").trim().to_string();
        let draft = matches!(
            parsed.get("draft").unwrap_or("").trim().to_ascii_lowercase().as_str(),
            "true" | "1" | "yes"
        );
        let pin_top = parsed
            .get("pinTop")
            .and_then(|value| value.trim().parse::<i64>().ok())
            .unwrap_or(0);
        let legacy_slug = parsed
            .get("slugId")
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or(slug)
            .to_string();
        let extra_json = parsed.extra_json(KNOWN_FIELDS);
        let body = parsed.body.clone();

        let mut image_files: Vec<PathBuf> = match fs::read_dir(dir) {
            Ok(entries) => entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| path.is_file() && is_image_path(path))
                .collect(),
            Err(error) => {
                report.errors.push(format!("{slug}: 读取目录失败：{error}"));
                Vec::new()
            }
        };
        image_files.sort_by_key(|path| {
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase()
        });

        let processed: Vec<(String, Result<ProcessedImage>)> = pool.install(|| {
            image_files
                .par_iter()
                .map(|path| {
                    let filename = path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string();
                    let bytes = match fs::read(path) {
                        Ok(value) => value,
                        Err(error) => return (filename, Err(error.into())),
                    };
                    let image = process_image(&bytes, &options.image)
                        .with_context(|| format!("处理 {filename} 失败"));
                    (filename, image)
                })
                .collect()
        });

        let mut new_photos = Vec::new();
        let mut ok_images: Vec<ProcessedImage> = Vec::new();
        let mut file_names = HashSet::new();
        for (filename, result) in processed {
            match result {
                Ok(image) => {
                    file_names.insert(filename.clone());
                    new_photos.push(NewPhoto {
                        filename,
                        blob_hash: image.hash.clone(),
                    });
                    ok_images.push(image);
                }
                Err(error) => report.errors.push(format!("{slug}: {error:#}")),
            }
        }

        if !ok_images.is_empty() {
            let tx = conn.transaction()?;
            for image in &ok_images {
                db::insert_blob(&tx, image)?;
            }
            tx.commit()?;
        }

        let refs = db::body_image_refs(&body);
        let unique_refs: HashSet<&str> = refs.iter().map(String::as_str).collect();
        for reference in &unique_refs {
            if !file_names.contains(*reference) {
                report.missing_refs.push(MissingRef {
                    album: slug.clone(),
                    file: (*reference).to_string(),
                });
            }
        }
        for filename in &file_names {
            if !unique_refs.contains(filename.as_str()) {
                report.unreferenced.push(UnreferencedPhoto {
                    album: slug.clone(),
                    file: filename.clone(),
                });
            }
        }

        let frontmatter_cover = parsed
            .get("image")
            .map(db::normalize_ref)
            .filter(|value| !value.is_empty());
        let cover_name = frontmatter_cover
            .filter(|value| file_names.contains(value))
            .or_else(|| {
                unique_refs
                    .iter()
                    .find(|value| file_names.contains(**value))
                    .map(|value| (*value).to_string())
            })
            .or_else(|| new_photos.first().map(|photo| photo.filename.clone()))
            .unwrap_or_default();

        let album_draft = AlbumDraft {
            slug: slug.clone(),
            title,
            published_at,
            description,
            body,
            draft,
            pin_top,
            cover_name,
            legacy_slug,
            extra_json,
        };

        match db::insert_album_with_photos(conn, &album_draft, &new_photos) {
            Ok(_) => {
                report.albums += 1;
                if draft {
                    report.drafts += 1;
                }
                report.photos += new_photos.len() as u64;
            }
            Err(error) => report.errors.push(format!("{slug}: 写入数据库失败：{error:#}")),
        }
    }

    if let Some(home) = home {
        let mut home_files: Vec<PathBuf> = fs::read_dir(&home)
            .map(|entries| {
                entries
                    .filter_map(Result::ok)
                    .map(|entry| entry.path())
                    .filter(|path| path.is_file() && is_home_image_path(path))
                    .collect()
            })
            .unwrap_or_default();
        home_files.sort_by_key(|path| {
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase()
        });
        let total = home_files.len() as u64;
        for (index, path) in home_files.iter().enumerate() {
            let filename = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            progress(ImportProgress {
                phase: ImportPhase::Home,
                message: filename.clone(),
                current: index as u64 + 1,
                total,
            });
            match fs::read(path)
                .map_err(anyhow::Error::from)
                .and_then(|bytes| process_image(&bytes, &options.image))
            {
                Ok(image) => match db::add_home_photo(conn, &filename, &image) {
                    Ok(_) => report.home_photos += 1,
                    Err(error) => report.errors.push(format!("首页图 {filename}: {error:#}")),
                },
                Err(error) => report.errors.push(format!("首页图 {filename}: {error:#}")),
            }
        }
    }

    db::gc_blobs(conn)?;
    report.blobs = conn.query_row("SELECT COUNT(*) FROM blobs", [], |row| row.get::<_, i64>(0))? as u64;
    report.elapsed_ms = started.elapsed().as_millis() as u64;

    progress(ImportProgress {
        phase: ImportPhase::Done,
        message: format!(
            "{} 个页面 / {} 张照片 / {} 张首页图",
            report.albums, report.photos, report.home_photos
        ),
        current: report.albums,
        total: report.albums,
    });

    Ok(report)
}

fn guess_date(slug: &str) -> String {
    // 24-06-09 -> 2024-06-09
    let first = slug.split('/').next().unwrap_or(slug);
    let parts: Vec<&str> = first.split('-').collect();
    if parts.len() == 3 && parts[0].len() == 2 && parts[1].len() == 2 && parts[2].len() == 2 {
        return format!("20{}-{}-{}", parts[0], parts[1], parts[2]);
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_momo_frontmatter() {
        let raw = "\u{feff}---\ntitle: '山东之旅'\npubDate: '2025-05-04'\ndraft: false\npinTop: 2\nimage: ./cover.webp\nslugId: 25-05-04\nunknown: keep-me\n---\n# 济南\n\n正文\n";
        let parsed = parse_frontmatter(raw);
        assert_eq!(parsed.get("title"), Some("山东之旅"));
        assert_eq!(parsed.get("pubDate"), Some("2025-05-04"));
        assert_eq!(parsed.get("pinTop"), Some("2"));
        assert_eq!(parsed.get("unknown"), Some("keep-me"));
        assert!(parsed.body.starts_with("# 济南"));
        assert!(parsed.extra_json(KNOWN_FIELDS).contains("keep-me"));
    }

    #[test]
    fn guesses_short_dates() {
        assert_eq!(guess_date("24-06-09"), "2024-06-09");
        assert_eq!(guess_date("markdown"), "");
    }
}
