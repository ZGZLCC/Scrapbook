//! 礼品包构建：Windows 单文件 exe、macOS .app + zip。
//!
//! Windows：复制阅读器 exe →（Windows 上）改 PE 图标 → 追加数据库 payload。
//! macOS：复制 .app → 改 Info.plist / icon.icns → 放进数据库 → ad-hoc 重签名 → 打 zip。

use std::fs::{self, File};
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{bail, Context, Result as AnyResult};
use apple_codesign::{SigningSettings, UnifiedSigner};
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use plist::Value as PlistValue;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use scrapbook_core::db as core_db;
use scrapbook_core::gift;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GiftOptions {
    /// windows | macos
    pub format: String,
    pub destination: String,
    pub name: String,
    pub icon_path: Option<String>,
    /// Windows exe 或 macOS .app/.zip 模板
    pub template: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GiftResult {
    pub path: String,
    pub size: u64,
    pub format: String,
    pub icon_applied: bool,
    pub template: String,
    pub warning: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GiftTemplates {
    pub platform: String,
    pub windows: Option<String>,
    pub macos: Option<String>,
}

struct IconAssets {
    png_256: Vec<u8>,
    ico_entries: Vec<(u32, Vec<u8>)>,
    icns: Vec<u8>,
}

pub fn templates(app: &AppHandle) -> GiftTemplates {
    GiftTemplates {
        platform: std::env::consts::OS.to_string(),
        windows: find_viewer_exe().map(|path| path.to_string_lossy().to_string()),
        macos: find_mac_app(app).map(|path| path.to_string_lossy().to_string()),
    }
}

pub fn preview(conn: &Connection, icon_path: Option<&str>) -> AnyResult<Vec<u8>> {
    let assets = build_icon_assets(conn, icon_path)?;
    Ok(assets.png_256)
}

pub fn create(conn: &Connection, options: &GiftOptions, app: &AppHandle) -> Result<GiftResult, String> {
    let format = options.format.to_lowercase();
    if format != "windows" && format != "macos" {
        return Err("未知礼品格式".into());
    }
    let name = safe_name(&options.name);
    let settings = core_db::read_settings(conn).map_err(to_err)?;
    let icon = build_icon_assets(conn, options.icon_path.as_deref()).map_err(to_err)?;

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_millis())
        .unwrap_or(0);
    let temp_db = std::env::temp_dir().join(format!(
        "scrapbook-gift-{}-{stamp}.scrapbook",
        std::process::id()
    ));
    let _ = fs::remove_file(&temp_db);

    let result = (|| -> Result<GiftResult, String> {
        core_db::export_database(conn, &temp_db, false).map_err(to_err)?;
        let id = gift::hash_file(&temp_db).map_err(to_err)?;
        let manifest = gift::GiftManifest {
            format: gift::GIFT_FORMAT,
            id: id.clone(),
            title: name.clone(),
            subtitle: settings.subtitle.clone(),
            created_at: core_db::now(),
        };

        if format == "windows" {
            create_windows(options, &manifest, &icon, &temp_db)
        } else {
            create_macos(app, options, &icon, &temp_db, &id)
        }
    })();

    let _ = fs::remove_file(&temp_db);
    result
}

fn create_windows(
    options: &GiftOptions,
    manifest: &gift::GiftManifest,
    icon: &IconAssets,
    temp_db: &Path,
) -> Result<GiftResult, String> {
    let viewer = match options.template.as_deref() {
        Some(path) if Path::new(path).is_file() => PathBuf::from(path),
        _ => find_viewer_exe().ok_or_else(|| {
            "找不到支持礼品模式的 Scrapbook 阅读器。请安装新版阅读器，或选择 scrapbook-viewer.exe 模板"
                .to_string()
        })?,
    };
    let destination = with_extension(&options.destination, "exe");
    let destination_path = PathBuf::from(&destination);
    if destination_path == viewer {
        return Err("不能覆盖阅读器本身".into());
    }
    if let Some(parent) = destination_path.parent() {
        fs::create_dir_all(parent).map_err(to_err)?;
    }
    if destination_path.exists() {
        fs::remove_file(&destination_path).map_err(to_err)?;
    }
    fs::copy(&viewer, &destination_path)
        .with_context(|| "复制阅读器失败")
        .map_err(to_err)?;

    let mut icon_applied = false;
    let mut warning = None;
    #[cfg(windows)]
    {
        match patch_windows_icon(&destination_path, &icon.ico_entries) {
            Ok(applied) => icon_applied = applied,
            Err(error) => warning = Some(format!("Windows 文件图标没有改成功：{error}")),
        }
    }
    #[cfg(not(windows))]
    {
        warning = Some(
            "在非 Windows 上生成的 Windows 礼品 exe，文件图标不会改；运行后的窗口/任务栏图标会用封面图。"
                .to_string(),
        );
    }

    gift::append_gift(&destination_path, manifest, &icon.png_256, temp_db).map_err(to_err)?;
    let size = fs::metadata(&destination_path)
        .map(|meta| meta.len())
        .unwrap_or(0);

    Ok(GiftResult {
        path: destination,
        size,
        format: "windows".into(),
        icon_applied,
        template: viewer.to_string_lossy().to_string(),
        warning,
    })
}

fn create_macos(
    app: &AppHandle,
    options: &GiftOptions,
    icon: &IconAssets,
    temp_db: &Path,
    id: &str,
) -> Result<GiftResult, String> {
    let template = resolve_mac_template(app, options.template.as_deref())
        .ok_or_else(|| "找不到 macOS Scrapbook.app 模板。请选择 macOS 构建产物里的 Scrapbook.app（或包含它的 zip）".to_string())?;
    let name = safe_name(&options.name);
    let destination = with_extension(&options.destination, "zip");
    let destination_path = PathBuf::from(&destination);
    if let Some(parent) = destination_path.parent() {
        fs::create_dir_all(parent).map_err(to_err)?;
    }

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_millis())
        .unwrap_or(0);
    let staging = std::env::temp_dir().join(format!(
        "scrapbook-macgift-{}-{stamp}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging).map_err(to_err)?;
    let bundle = staging.join(format!("{name}.app"));

    let result = (|| -> Result<GiftResult, String> {
        copy_dir_all(&template, &bundle).map_err(to_err)?;
        let contents = bundle.join("Contents");
        let resources = contents.join("Resources");
        let info_path = contents.join("Info.plist");
        if !info_path.is_file() {
            return Err("macOS 模板缺少 Contents/Info.plist".into());
        }

        let mut info = PlistValue::from_file(&info_path)
            .with_context(|| "读取 Info.plist 失败")
            .map_err(to_err)?;
        let dict = info
            .as_dictionary_mut()
            .ok_or_else(|| "Info.plist 不是字典".to_string())?;
        let icon_name = dict
            .get("CFBundleIconFile")
            .and_then(|value| value.as_string())
            .map(|value| {
                if value.to_ascii_lowercase().ends_with(".icns") {
                    value.to_string()
                } else {
                    format!("{value}.icns")
                }
            })
            .unwrap_or_else(|| "icon.icns".to_string());
        let bundled_id = format!(
            "com.scrapbook.gift.{}",
            id.chars()
                .filter(|ch| ch.is_ascii_alphanumeric())
                .take(12)
                .collect::<String>()
                .to_ascii_lowercase()
        );
        dict.insert("CFBundleName".into(), PlistValue::String(name.clone()));
        dict.insert(
            "CFBundleDisplayName".into(),
            PlistValue::String(name.clone()),
        );
        dict.insert(
            "CFBundleIdentifier".into(),
            PlistValue::String(bundled_id),
        );
        dict.insert(
            "CFBundleIconFile".into(),
            PlistValue::String(icon_name.clone()),
        );
        info.to_file_xml(&info_path).map_err(to_err)?;

        fs::create_dir_all(&resources).map_err(to_err)?;
        fs::write(resources.join(&icon_name), &icon.icns).map_err(to_err)?;
        fs::copy(temp_db, resources.join("gift.scrapbook")).map_err(to_err)?;
        let _ = fs::remove_dir_all(contents.join("_CodeSignature"));

        sign_mac_bundle(&bundle)?;
        zip_mac_app(&bundle, &destination_path, &name).map_err(to_err)?;

        let size = fs::metadata(&destination_path)
            .map(|meta| meta.len())
            .unwrap_or(0);
        Ok(GiftResult {
            path: destination,
            size,
            format: "macos".into(),
            icon_applied: true,
            template: template.to_string_lossy().to_string(),
            warning: Some(format!(
                "macOS 礼品 zip 已生成。对方解压后需右键「打开」{}，首次会被 Gatekeeper 询问。",
                name
            )),
        })
    })();

    let _ = fs::remove_dir_all(&staging);
    result
}

fn build_icon_assets(conn: &Connection, icon_path: Option<&str>) -> AnyResult<IconAssets> {
    let image = match icon_path {
        Some(path) if !path.trim().is_empty() => {
            let bytes = fs::read(path).with_context(|| format!("读取图标失败：{path}"))?;
            image::load_from_memory(&bytes).context("无法解析图标图片")?
        }
        _ => auto_icon_image(conn)?,
    };
    let image = square_crop(image);

    let sizes = [16u32, 32, 48, 64, 128, 256, 512, 1024];
    let mut pngs: Vec<(u32, Vec<u8>)> = Vec::new();
    for size in sizes {
        let resized = image.resize_exact(size, size, image::imageops::FilterType::Lanczos3);
        pngs.push((size, png_bytes(&resized)?));
    }

    let ico_entries: Vec<(u32, Vec<u8>)> = pngs
        .iter()
        .filter(|(size, _)| *size <= 256)
        .map(|(size, bytes)| (*size, bytes.clone()))
        .collect();
    let icns = make_icns(&pngs);
    let png_256 = pngs
        .iter()
        .find(|(size, _)| *size == 256)
        .map(|(_, bytes)| bytes.clone())
        .unwrap_or_default();

    Ok(IconAssets {
        png_256,
        ico_entries,
        icns,
    })
}

fn auto_icon_image(conn: &Connection) -> AnyResult<DynamicImage> {
    let hash = core_db::list_home_photos(conn)?
        .into_iter()
        .next()
        .map(|photo| photo.blob_hash)
        .or_else(|| {
            core_db::list_albums(conn, true)
                .ok()
                .and_then(|albums| albums.into_iter().find_map(|album| album.cover_hash))
        });
    if let Some(hash) = hash {
        if let Ok(bytes) = core_db::read_image(conn, &hash, core_db::ImageSize::Full) {
            if let Ok(image) = image::load_from_memory(&bytes) {
                return Ok(image);
            }
        }
    }
    Ok(default_icon_image())
}

fn square_crop(image: DynamicImage) -> DynamicImage {
    let (width, height) = (image.width(), image.height());
    let size = width.min(height);
    image.crop_imm((width - size) / 2, (height - size) / 2, size, size)
}

fn png_bytes(image: &DynamicImage) -> AnyResult<Vec<u8>> {
    let mut cursor = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image.to_rgba8()).write_to(&mut cursor, ImageFormat::Png)?;
    Ok(cursor.into_inner())
}

fn make_icns(pngs: &[(u32, Vec<u8>)]) -> Vec<u8> {
    const TYPES: &[(u32, &[u8; 4])] = &[
        (16, b"icp4"),
        (32, b"icp5"),
        (64, b"icp6"),
        (128, b"ic07"),
        (256, b"ic08"),
        (512, b"ic09"),
        (1024, b"ic10"),
    ];
    let mut chunks: Vec<(&[u8; 4], Vec<u8>)> = Vec::new();
    for (size, bytes) in pngs {
        if let Some((_, kind)) = TYPES.iter().find(|(candidate, _)| candidate == size) {
            chunks.push((*kind, bytes.clone()));
        }
    }
    let total = 8 + chunks
        .iter()
        .map(|(_, bytes)| 8 + bytes.len())
        .sum::<usize>();
    let mut out = Vec::with_capacity(total);
    out.extend(b"icns");
    out.extend((total as u32).to_be_bytes());
    for (kind, bytes) in chunks {
        out.extend(kind);
        out.extend(((8 + bytes.len()) as u32).to_be_bytes());
        out.extend(bytes);
    }
    out
}

fn default_icon_image() -> DynamicImage {
    let size = 1024u32;
    let mut image = RgbaImage::new(size, size);
    for y in 0..size {
        let ratio = y as f32 / (size - 1) as f32;
        for x in 0..size {
            let dx = x as f32 - size as f32 * 0.62;
            let dy = y as f32 - size as f32 * 0.34;
            let glow = (1.0 - (dx * dx + dy * dy).sqrt() / (size as f32 * 0.3))
                .clamp(0.0, 1.0)
                .powf(1.7);
            let r = (246.0 * (1.0 - ratio) + 118.0 * ratio + glow * 40.0).clamp(0.0, 255.0);
            let g = (205.0 * (1.0 - ratio) + 150.0 * ratio + glow * 32.0).clamp(0.0, 255.0);
            let b = (170.0 * (1.0 - ratio) + 186.0 * ratio + glow * 20.0).clamp(0.0, 255.0);
            image.put_pixel(x, y, Rgba([r as u8, g as u8, b as u8, 255]));
        }
    }
    DynamicImage::ImageRgba8(image)
}

fn safe_name(input: &str) -> String {
    let cleaned: String = input
        .chars()
        .map(|ch| match ch {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
            '\n' | '\r' | '\t' => ' ',
            other => other,
        })
        .collect();
    let cleaned = cleaned.trim().trim_matches('.').trim();
    if cleaned.is_empty() {
        "Scrapbook".to_string()
    } else {
        cleaned.chars().take(80).collect()
    }
}

fn with_extension(path: &str, extension: &str) -> String {
    let candidate = Path::new(path);
    if candidate
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| value.eq_ignore_ascii_case(extension))
        == Some(true)
    {
        return path.to_string();
    }
    format!("{path}.{extension}")
}

fn to_err(error: impl std::fmt::Display) -> String {
    format!("{error:#}")
}

// ---------------------------------------------------------------------------
// 模板查找
// ---------------------------------------------------------------------------

fn find_viewer_exe() -> Option<PathBuf> {
    if let Ok(value) = std::env::var("SCRAPBOOK_VIEWER_EXE") {
        let path = PathBuf::from(value);
        if path.is_file() && viewer_supports_gift(&path) {
            return Some(path);
        }
    }

    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if let Some(parent) = dir.parent() {
                candidates.push(parent.join("release").join("scrapbook-viewer.exe"));
                candidates.push(parent.join("release").join("Scrapbook.exe"));
                candidates.push(parent.join("Scrapbook").join("scrapbook-viewer.exe"));
                candidates.push(parent.join("Scrapbook").join("Scrapbook.exe"));
            }
            candidates.push(dir.join("scrapbook-viewer.exe"));
            candidates.push(dir.join("Scrapbook.exe"));
        }
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let base = PathBuf::from(local);
        candidates.push(base.join("Scrapbook").join("scrapbook-viewer.exe"));
        candidates.push(base.join("Scrapbook").join("Scrapbook.exe"));
    }
    if let Ok(program) = std::env::var("PROGRAMFILES") {
        let base = PathBuf::from(program);
        candidates.push(base.join("Scrapbook").join("scrapbook-viewer.exe"));
    }

    candidates
        .into_iter()
        .find(|path| path.is_file() && viewer_supports_gift(path))
}

fn viewer_supports_gift(path: &Path) -> bool {
    fs::read(path)
        .map(|bytes| {
            bytes
                .windows(b"SCRAPBOOKGIFT01".len())
                .any(|window| window == b"SCRAPBOOKGIFT01")
        })
        .unwrap_or(false)
}

fn find_mac_app(app: &AppHandle) -> Option<PathBuf> {
    if let Ok(value) = std::env::var("SCRAPBOOK_MAC_APP") {
        let path = PathBuf::from(value);
        if is_mac_app(&path) {
            return Some(path);
        }
    }

    let mut candidates = Vec::new();
    candidates.push(PathBuf::from("/Applications/Scrapbook.app"));
    if let Ok(home) = std::env::var("HOME") {
        candidates.push(PathBuf::from(home).join("Applications").join("Scrapbook.app"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("Scrapbook.app"));
            if let Some(parent) = dir.parent() {
                candidates.push(parent.join("Scrapbook.app"));
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("Scrapbook.app"));
        candidates.push(cwd.join("release").join("Scrapbook.app"));
    }
    let _ = app;
    candidates.into_iter().find(|path| is_mac_app(path))
}

fn is_mac_app(path: &Path) -> bool {
    path.is_dir()
        && path.extension().and_then(|value| value.to_str()) == Some("app")
        && path.join("Contents").join("Info.plist").is_file()
        && path.join("Contents").join("MacOS").is_dir()
}

fn resolve_mac_template(app: &AppHandle, template: Option<&str>) -> Option<PathBuf> {
    let Some(template) = template else {
        return find_mac_app(app);
    };
    let path = PathBuf::from(template);
    if is_mac_app(&path) {
        return Some(path);
    }
    if path.is_dir() {
        return find_app_below(&path, 4);
    }
    if path.extension().and_then(|value| value.to_str()) == Some("zip") {
        let hash = gift::hash_file(&path).ok()?;
        let cache = app.path().app_cache_dir().ok()?.join("mac-template").join(hash);
        let marker = cache.join(".ready");
        if !marker.is_file() {
            let _ = fs::remove_dir_all(&cache);
            fs::create_dir_all(&cache).ok()?;
            extract_zip(&path, &cache).ok()?;
            let _ = fs::write(&marker, b"ok");
        }
        return find_app_below(&cache, 5);
    }
    None
}

fn find_app_below(directory: &Path, depth: usize) -> Option<PathBuf> {
    if is_mac_app(directory) {
        return Some(directory.to_path_buf());
    }
    if depth == 0 || !directory.is_dir() {
        return None;
    }
    let entries = fs::read_dir(directory).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        if let Some(found) = find_app_below(&path, depth - 1) {
            return Some(found);
        }
    }
    None
}

fn extract_zip(archive_path: &Path, destination: &Path) -> AnyResult<()> {
    let file = File::open(archive_path)?;
    let mut archive = ZipArchive::new(file)?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let Some(relative) = entry.enclosed_name().map(|path| path.to_path_buf()) else {
            continue;
        };
        let output = destination.join(relative);
        if entry.is_dir() {
            fs::create_dir_all(&output)?;
            continue;
        }
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut target = File::create(&output)?;
        std::io::copy(&mut entry, &mut target)?;
    }
    Ok(())
}

fn copy_dir_all(source: &Path, destination: &Path) -> AnyResult<()> {
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let from = entry.path();
        let to = destination.join(entry.file_name());
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            copy_dir_all(&from, &to)?;
        } else if file_type.is_symlink() {
            #[cfg(unix)]
            {
                let target = fs::read_link(&from)?;
                std::os::unix::fs::symlink(target, &to)?;
            }
            #[cfg(not(unix))]
            {
                fs::copy(&from, &to)?;
            }
        } else {
            fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

fn sign_mac_bundle(bundle: &Path) -> Result<(), String> {
    let settings = SigningSettings::default();
    let signer = UnifiedSigner::new(settings);
    if let Err(error) = signer.sign_path_in_place(bundle) {
        #[cfg(target_os = "macos")]
        {
            let status = std::process::Command::new("codesign")
                .args(["--force", "--deep", "--sign", "-"])
                .arg(bundle)
                .status();
            if matches!(status, Ok(value) if value.success()) {
                return Ok(());
            }
        }
        return Err(format!("macOS ad-hoc 签名失败：{error}"));
    }
    Ok(())
}

fn zip_mac_app(bundle: &Path, destination: &Path, name: &str) -> AnyResult<()> {
    if destination.exists() {
        fs::remove_file(destination)?;
    }
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
    }
    let file = File::create(destination)?;
    let mut writer = ZipWriter::new(file);
    let root = format!("{name}.app");
    let options_dir = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .unix_permissions(0o755);
    let options_file = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .unix_permissions(0o644);
    let options_exec = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .unix_permissions(0o755);

    writer.add_directory(&root, options_dir)?;
    add_zip_dir(&mut writer, bundle, &root, &options_dir, &options_file, &options_exec)?;
    writer.start_file(
        "使用说明.txt",
        SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .unix_permissions(0o644),
    )?;
    writeln!(
        writer,
        "Scrapbook 礼品\n\n1. 解压后，右键「{name}.app」→「打开」。\n2. 如果系统提示无法验证开发者，再点一次「打开」。\n3. 之后就可以像普通 App 一样双击。"
    )?;
    writer.finish()?;
    Ok(())
}

fn add_zip_dir(
    writer: &mut ZipWriter<File>,
    directory: &Path,
    zip_prefix: &str,
    options_dir: &SimpleFileOptions,
    options_file: &SimpleFileOptions,
    options_exec: &SimpleFileOptions,
) -> AnyResult<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let zip_path = format!("{zip_prefix}/{name}");
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            writer.add_directory(&zip_path, *options_dir)?;
            add_zip_dir(writer, &path, &zip_path, options_dir, options_file, options_exec)?;
        } else if file_type.is_symlink() {
            #[cfg(unix)]
            {
                let target = fs::read_link(&path)?;
                let options = SimpleFileOptions::default().unix_permissions(0o120777);
                writer.start_file(&zip_path, options)?;
                writer.write_all(target.to_string_lossy().as_bytes())?;
            }
        } else {
            let executable = zip_path.contains("/Contents/MacOS/");
            let options = if executable { options_exec } else { options_file };
            writer.start_file(&zip_path, *options)?;
            let mut input = File::open(&path)?;
            std::io::copy(&mut input, writer)?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Windows PE 图标
// ---------------------------------------------------------------------------

#[cfg(windows)]
fn patch_windows_icon(exe: &Path, entries: &[(u32, Vec<u8>)]) -> AnyResult<bool> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::LibraryLoader::{
        BeginUpdateResourceW, EndUpdateResourceW, UpdateResourceW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{RT_GROUP_ICON, RT_ICON};

    if entries.is_empty() {
        return Ok(false);
    }
    let wide: Vec<u16> = exe
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let handle: HANDLE = unsafe { BeginUpdateResourceW(PCWSTR(wide.as_ptr()), false) }
        .with_context(|| "无法打开 exe 资源")?;

    let mut success = true;
    for (index, (_, bytes)) in entries.iter().enumerate() {
        let id = (index + 1) as u16;
        let result = unsafe {
            UpdateResourceW(
                handle,
                RT_ICON,
                PCWSTR(id as *const u16),
                0,
                Some(bytes.as_ptr() as *const core::ffi::c_void),
                bytes.len() as u32,
            )
        };
        if result.is_err() {
            success = false;
            break;
        }
    }

    if success {
        let mut group = Vec::new();
        group.extend(0u16.to_le_bytes());
        group.extend(1u16.to_le_bytes());
        group.extend((entries.len() as u16).to_le_bytes());
        for (index, (size, bytes)) in entries.iter().enumerate() {
            let dimension = if *size >= 256 { 0 } else { *size as u8 };
            group.push(dimension);
            group.push(dimension);
            group.push(0);
            group.push(0);
            group.extend(1u16.to_le_bytes());
            group.extend(32u16.to_le_bytes());
            group.extend((bytes.len() as u32).to_le_bytes());
            group.extend(((index + 1) as u16).to_le_bytes());
        }
        let result = unsafe {
            UpdateResourceW(
                handle,
                RT_GROUP_ICON,
                PCWSTR(1 as *const u16),
                0,
                Some(group.as_ptr() as *const core::ffi::c_void),
                group.len() as u32,
            )
        };
        success = result.is_ok();
    }

    let end = unsafe { EndUpdateResourceW(handle, false) };
    if !success || end.is_err() {
        bail!("写入 exe 图标资源失败");
    }
    Ok(true)
}

#[cfg(not(windows))]
#[allow(dead_code)]
fn patch_windows_icon(_exe: &Path, _entries: &[(u32, Vec<u8>)]) -> AnyResult<bool> {
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn icns_has_expected_entries() {
        let pngs: Vec<(u32, Vec<u8>)> = [16u32, 32, 48, 64, 128, 256, 512, 1024]
            .iter()
            .map(|size| (*size, vec![1, 2, 3, 4]))
            .collect();
        let icns = make_icns(&pngs);
        assert_eq!(&icns[0..4], b"icns");
        let total = u32::from_be_bytes(icns[4..8].try_into().unwrap()) as usize;
        assert_eq!(total, icns.len());
        assert!(icns.windows(4).any(|window| window == b"ic07"));
        assert!(icns.windows(4).any(|window| window == b"ic10"));
    }

    #[test]
    fn zip_preserves_macos_permissions() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("测试.app");
        fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        fs::create_dir_all(app.join("Contents/Resources")).unwrap();
        fs::write(app.join("Contents/MacOS/test"), b"fake macho").unwrap();
        fs::write(app.join("Contents/Info.plist"), b"<plist/>").unwrap();
        fs::write(app.join("Contents/Resources/icon.icns"), b"icns").unwrap();

        let zip_path = dir.path().join("gift.zip");
        zip_mac_app(&app, &zip_path, "测试").unwrap();
        let mut archive = ZipArchive::new(File::open(&zip_path).unwrap()).unwrap();
        let mut names = Vec::new();
        for index in 0..archive.len() {
            names.push(archive.by_index(index).unwrap().name().to_string());
        }
        assert!(names.iter().any(|name| name == "测试.app/Contents/MacOS/test"));
        assert!(names.iter().any(|name| name == "使用说明.txt"));

        let mut executable = archive
            .by_name("测试.app/Contents/MacOS/test")
            .unwrap();
        let mut text = String::new();
        executable.read_to_string(&mut text).unwrap();
        assert_eq!(text, "fake macho");
        assert_eq!(executable.unix_mode().map(|mode| mode & 0o777), Some(0o755));
        drop(executable);

        let info = archive.by_name("测试.app/Contents/Info.plist").unwrap();
        assert_eq!(info.unix_mode().map(|mode| mode & 0o777), Some(0o644));
    }
}
