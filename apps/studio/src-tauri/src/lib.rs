//! Scrapbook Studio：读写 `.scrapbook` 数据库。
//! 图片通过自定义协议从数据库里取，前端不需要知道文件路径。

use std::collections::HashSet;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::Result as AnyResult;
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use tauri::http::{Request, Response};
use tauri::{AppHandle, Manager, State};

use scrapbook_core::db as core_db;
use scrapbook_core::gift;
use scrapbook_core::images::{process_image, ProcessOptions};
use scrapbook_core::models::{
    AlbumDetail, AlbumDraft, AlbumSummary, HomePhoto, Photo, ScrapbookInfo, Settings,
};

#[derive(Default)]
pub struct StudioState {
    db: Mutex<Option<DbSession>>,
}

struct DbSession {
    conn: Connection,
    path: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentDatabase {
    pub path: String,
    pub title: String,
    pub subtitle: String,
    pub opened_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupInfo {
    pub path: Option<String>,
    pub recent: Vec<RecentDatabase>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddPhotosResult {
    pub added: Vec<Photo>,
    pub errors: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddHomePhotosResult {
    pub added: Vec<HomePhoto>,
    pub errors: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GiftResult {
    pub path: String,
    pub size: u64,
    pub viewer: String,
}

fn to_err(error: impl std::fmt::Display) -> String {
    format!("{error:#}")
}

fn with_session<T>(
    state: &State<'_, StudioState>,
    act: impl FnOnce(&mut DbSession) -> Result<T, String>,
) -> Result<T, String> {
    let mut guard = state.db.lock().map_err(|_| "数据库状态异常".to_string())?;
    let session = guard
        .as_mut()
        .ok_or_else(|| "还没有打开数据库".to_string())?;
    act(session)
}

#[tauri::command]
fn startup_info(app: AppHandle) -> StartupInfo {
    StartupInfo {
        path: find_db_arg(std::env::args()),
        recent: read_recent(&app),
    }
}

#[tauri::command]
fn create_database(
    path: String,
    overwrite: Option<bool>,
    app: AppHandle,
    state: State<'_, StudioState>,
) -> Result<ScrapbookInfo, String> {
    let path_buf = PathBuf::from(&path);
    if path_buf.exists() {
        if overwrite == Some(true) {
            fs::remove_file(&path_buf).map_err(to_err)?;
        } else {
            return Err("数据库已存在".into());
        }
    }
    let conn = core_db::create_database(&path_buf).map_err(to_err)?;
    let info = core_db::db_info(&conn, &path_buf).map_err(to_err)?;
    {
        let mut guard = state.db.lock().map_err(|_| "数据库状态异常".to_string())?;
        *guard = Some(DbSession {
            conn,
            path: path_buf,
        });
    }
    set_title(&app, &info.title);
    remember(&app, &info);
    Ok(info)
}

#[tauri::command]
fn open_database(
    path: String,
    app: AppHandle,
    state: State<'_, StudioState>,
) -> Result<ScrapbookInfo, String> {
    let path_buf = PathBuf::from(&path);
    let conn = core_db::open_database(&path_buf, core_db::DbMode::Studio).map_err(to_err)?;
    let info = core_db::db_info(&conn, &path_buf).map_err(to_err)?;
    {
        let mut guard = state.db.lock().map_err(|_| "数据库状态异常".to_string())?;
        *guard = Some(DbSession {
            conn,
            path: path_buf,
        });
    }
    set_title(&app, &info.title);
    remember(&app, &info);
    Ok(info)
}

#[tauri::command]
fn current_database(state: State<'_, StudioState>) -> Result<Option<ScrapbookInfo>, String> {
    let guard = state.db.lock().map_err(|_| "数据库状态异常".to_string())?;
    let Some(session) = guard.as_ref() else {
        return Ok(None);
    };
    core_db::db_info(&session.conn, &session.path)
        .map(Some)
        .map_err(to_err)
}

#[tauri::command]
fn settings(state: State<'_, StudioState>) -> Result<Settings, String> {
    with_session(&state, |session| {
        core_db::read_settings(&session.conn).map_err(to_err)
    })
}

#[tauri::command]
fn save_settings(settings: Settings, state: State<'_, StudioState>) -> Result<(), String> {
    with_session(&state, |session| {
        core_db::write_settings(&session.conn, &settings).map_err(to_err)
    })
}

#[tauri::command]
fn albums(state: State<'_, StudioState>) -> Result<Vec<AlbumSummary>, String> {
    with_session(&state, |session| {
        core_db::list_albums(&session.conn, true).map_err(to_err)
    })
}

#[tauri::command]
fn album(slug: String, state: State<'_, StudioState>) -> Result<AlbumDetail, String> {
    with_session(&state, |session| {
        core_db::get_album(&session.conn, &slug, true).map_err(to_err)
    })
}

#[tauri::command]
fn home_photos(state: State<'_, StudioState>) -> Result<Vec<HomePhoto>, String> {
    with_session(&state, |session| {
        core_db::list_home_photos(&session.conn).map_err(to_err)
    })
}

#[tauri::command]
fn create_album(draft: AlbumDraft, state: State<'_, StudioState>) -> Result<(), String> {
    with_session(&state, |session| {
        core_db::create_album(&session.conn, &draft).map_err(to_err)
    })
}

#[tauri::command]
fn update_album(draft: AlbumDraft, state: State<'_, StudioState>) -> Result<(), String> {
    with_session(&state, |session| {
        core_db::update_album(&session.conn, &draft).map_err(to_err)
    })
}

#[tauri::command]
fn delete_album(slug: String, state: State<'_, StudioState>) -> Result<(), String> {
    with_session(&state, |session| {
        core_db::delete_album(&session.conn, &slug).map_err(to_err)
    })
}

#[tauri::command]
fn add_photos(
    album_slug: String,
    paths: Vec<String>,
    state: State<'_, StudioState>,
) -> Result<AddPhotosResult, String> {
    with_session(&state, |session| {
        let mut added = Vec::new();
        let mut errors = Vec::new();
        let options = ProcessOptions::default();
        for path in paths {
            let path_buf = PathBuf::from(&path);
            let filename = path_buf
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            let bytes = match fs::read(&path_buf) {
                Ok(bytes) => bytes,
                Err(error) => {
                    errors.push(format!("{filename}: 读取失败：{error}"));
                    continue;
                }
            };
            match process_image(&bytes, &options) {
                Ok(image) => {
                    let unique = match unique_filename(&session.conn, &album_slug, &filename) {
                        Ok(value) => value,
                        Err(error) => {
                            errors.push(format!("{filename}: {error}"));
                            continue;
                        }
                    };
                    match core_db::add_photo(&mut session.conn, &album_slug, &unique, &image) {
                        Ok(photo) => added.push(photo),
                        Err(error) => errors.push(format!("{filename}: {error:#}")),
                    }
                }
                Err(error) => errors.push(format!("{filename}: {error:#}")),
            }
        }
        Ok(AddPhotosResult { added, errors })
    })
}

#[tauri::command]
fn add_home_photos(
    paths: Vec<String>,
    state: State<'_, StudioState>,
) -> Result<AddHomePhotosResult, String> {
    with_session(&state, |session| {
        let mut added = Vec::new();
        let mut errors = Vec::new();
        let options = ProcessOptions::default();
        for path in paths {
            let path_buf = PathBuf::from(&path);
            let filename = path_buf
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            let bytes = match fs::read(&path_buf) {
                Ok(bytes) => bytes,
                Err(error) => {
                    errors.push(format!("{filename}: 读取失败：{error}"));
                    continue;
                }
            };
            match process_image(&bytes, &options) {
                Ok(image) => match core_db::add_home_photo(&mut session.conn, &filename, &image) {
                    Ok(photo) => added.push(photo),
                    Err(error) => errors.push(format!("{filename}: {error:#}")),
                },
                Err(error) => errors.push(format!("{filename}: {error:#}")),
            }
        }
        Ok(AddHomePhotosResult { added, errors })
    })
}

#[tauri::command]
fn set_cover(
    album_slug: String,
    filename: String,
    state: State<'_, StudioState>,
) -> Result<(), String> {
    with_session(&state, |session| {
        core_db::set_cover(&session.conn, &album_slug, &filename).map_err(to_err)
    })
}

#[tauri::command]
fn delete_photo(
    album_slug: String,
    filename: String,
    state: State<'_, StudioState>,
) -> Result<(), String> {
    with_session(&state, |session| {
        core_db::delete_photo(&mut session.conn, &album_slug, &filename).map_err(to_err)
    })
}

#[tauri::command]
fn delete_home_photo(id: i64, state: State<'_, StudioState>) -> Result<(), String> {
    with_session(&state, |session| {
        core_db::delete_home_photo(&session.conn, id).map_err(to_err)
    })
}

#[tauri::command]
fn reorder_home_photos(ids: Vec<i64>, state: State<'_, StudioState>) -> Result<(), String> {
    with_session(&state, |session| {
        core_db::reorder_home_photos(&mut session.conn, &ids).map_err(to_err)
    })
}

#[tauri::command]
fn export_database(destination: String, state: State<'_, StudioState>) -> Result<(), String> {
    with_session(&state, |session| {
        core_db::export_database(&session.conn, Path::new(&destination)).map_err(to_err)
    })
}

#[tauri::command]
fn reveal_database(app: AppHandle, state: State<'_, StudioState>) -> Result<(), String> {
    let path = {
        let guard = state.db.lock().map_err(|_| "数据库状态异常".to_string())?;
        guard
            .as_ref()
            .map(|session| session.path.clone())
            .ok_or_else(|| "还没有打开数据库".to_string())?
    };
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .reveal_item_in_dir(path)
        .map_err(|error| error.to_string())
}

/// 礼品模式：Viewer 副本 + 数据库 + 256px 图标，合成一个可双击的 exe。
#[tauri::command]
fn create_gift(
    destination: String,
    viewer_path: Option<String>,
    state: State<'_, StudioState>,
) -> Result<GiftResult, String> {
    with_session(&state, |session| {
        let viewer = match viewer_path {
            Some(path) if Path::new(&path).is_file() => PathBuf::from(path),
            _ => find_viewer_exe().ok_or_else(|| {
                "找不到 Scrapbook 阅读器。请先安装阅读器，或把 SCRAPBOOK_VIEWER_EXE 指向 scrapbook-viewer.exe"
                    .to_string()
            })?,
        };

        let temp = std::env::temp_dir().join(format!(
            "scrapbook-gift-{}.scrapbook",
            std::process::id()
        ));
        let _ = fs::remove_file(&temp);

        let result = (|| -> Result<GiftResult, String> {
            core_db::export_database(&session.conn, &temp).map_err(to_err)?;
            let icon = make_gift_icon(&session.conn).map_err(to_err)?;
            let id = gift::hash_file(&temp).map_err(to_err)?;
            let settings = core_db::read_settings(&session.conn).map_err(to_err)?;
            let manifest = gift::GiftManifest {
                format: gift::GIFT_FORMAT,
                id,
                title: settings.title,
                subtitle: settings.subtitle,
                created_at: core_db::now(),
            };

            let mut destination = PathBuf::from(&destination);
            if destination
                .extension()
                .and_then(|value| value.to_str())
                .map(|value| value.eq_ignore_ascii_case("exe"))
                != Some(true)
            {
                destination.set_extension("exe");
            }

            gift::write_gift(&destination, &viewer, &manifest, &icon, &temp).map_err(to_err)?;
            let size = fs::metadata(&destination)
                .map(|meta| meta.len())
                .unwrap_or(0);
            Ok(GiftResult {
                path: destination.to_string_lossy().to_string(),
                size,
                viewer: viewer.to_string_lossy().to_string(),
            })
        })();

        let _ = fs::remove_file(&temp);
        result
    })
}

fn make_gift_icon(conn: &Connection) -> AnyResult<Vec<u8>> {
    let hash = core_db::list_home_photos(conn)?
        .into_iter()
        .next()
        .map(|photo| photo.blob_hash)
        .or_else(|| {
            core_db::list_albums(conn, true)
                .ok()
                .and_then(|albums| albums.into_iter().find_map(|album| album.cover_hash))
        });

    let image = hash
        .and_then(|hash| core_db::read_image(conn, &hash, core_db::ImageSize::Full).ok())
        .and_then(|bytes| image::load_from_memory(&bytes).ok())
        .map(square_crop)
        .unwrap_or_else(default_gift_icon);

    let resized = image.resize_exact(256, 256, image::imageops::FilterType::Lanczos3);
    let mut cursor = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(resized.to_rgba8()).write_to(&mut cursor, ImageFormat::Png)?;
    Ok(cursor.into_inner())
}

fn square_crop(image: DynamicImage) -> DynamicImage {
    let (width, height) = (image.width(), image.height());
    let size = width.min(height);
    image.crop_imm((width - size) / 2, (height - size) / 2, size, size)
}

fn default_gift_icon() -> DynamicImage {
    let size = 512u32;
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

/// 旧版阅读器不认识礼品 payload；用二进制里的 magic 判断，避免拿旧 exe 生成坏礼品。
fn viewer_supports_gift(path: &Path) -> bool {
    fs::read(path)
        .map(|bytes| {
            bytes
                .windows(b"SCRAPBOOKGIFT01".len())
                .any(|window| window == b"SCRAPBOOKGIFT01")
        })
        .unwrap_or(false)
}

fn unique_filename(conn: &Connection, slug: &str, original: &str) -> Result<String, String> {
    let mut stmt = conn
        .prepare(
            "SELECT p.filename FROM photos p JOIN albums a ON a.id = p.album_id WHERE a.slug = ?1",
        )
        .map_err(to_err)?;
    let names: HashSet<String> = stmt
        .query_map(params![slug], |row| row.get(0))
        .map_err(to_err)?
        .collect::<rusqlite::Result<HashSet<_>>>()
        .map_err(to_err)?;
    if !names.contains(original) {
        return Ok(original.to_string());
    }
    let path = Path::new(original);
    let stem = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let ext = path
        .extension()
        .map(|value| value.to_string_lossy().to_string());
    for index in 1..10_000 {
        let candidate = match &ext {
            Some(ext) => format!("{stem}-{index}.{ext}"),
            None => format!("{stem}-{index}"),
        };
        if !names.contains(&candidate) {
            return Ok(candidate);
        }
    }
    Err("同名照片过多".into())
}

// ---------------------------------------------------------------------------
// 图片协议
// ---------------------------------------------------------------------------

fn handle_protocol(app: &AppHandle, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
    let path = request.uri().path();
    let Some(rest) = path.strip_prefix("/img/") else {
        return not_found();
    };
    let mut parts = rest.split('/');
    let Some(hash) = parts.next() else {
        return not_found();
    };
    let Some(size) = parts.next().and_then(core_db::ImageSize::parse) else {
        return not_found();
    };

    let state = app.state::<StudioState>();
    let guard = match state.db.lock() {
        Ok(guard) => guard,
        Err(_) => return not_found(),
    };
    let Some(session) = guard.as_ref() else {
        return not_found();
    };
    match core_db::read_image(&session.conn, hash, size) {
        Ok(bytes) => Response::builder()
            .status(200)
            .header("Content-Type", "image/webp")
            .header("Cache-Control", "public, max-age=31536000, immutable")
            .body(bytes)
            .unwrap_or_else(|_| not_found()),
        Err(_) => not_found(),
    }
}

fn not_found() -> Response<Vec<u8>> {
    Response::builder()
        .status(404)
        .body(Vec::new())
        .unwrap_or_else(|_| Response::new(Vec::new()))
}

// ---------------------------------------------------------------------------
// 最近打开 / 窗口标题
// ---------------------------------------------------------------------------

fn set_title(app: &AppHandle, title: &str) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_title(&format!("Scrapbook Studio — {title}"));
    }
}

fn recent_file(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join("recent.json"))
}

fn read_recent(app: &AppHandle) -> Vec<RecentDatabase> {
    let Some(file) = recent_file(app) else {
        return Vec::new();
    };
    fs::read_to_string(file)
        .ok()
        .map(|raw| raw.trim_start_matches('\u{feff}').to_string())
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn remember(app: &AppHandle, info: &ScrapbookInfo) {
    let mut list = read_recent(app);
    list.retain(|item| item.path != info.path);
    list.insert(
        0,
        RecentDatabase {
            path: info.path.clone(),
            title: info.title.clone(),
            subtitle: info.subtitle.clone(),
            opened_at: core_db::now(),
        },
    );
    list.truncate(12);
    if let Some(file) = recent_file(app) {
        if let Some(parent) = file.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&list) {
            let _ = fs::write(file, json);
        }
    }
}

fn find_db_arg<I: IntoIterator<Item = String>>(args: I) -> Option<String> {
    args.into_iter()
        .skip(1)
        .find(|arg| arg.to_ascii_lowercase().ends_with(".scrapbook") && Path::new(arg).is_file())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(StudioState::default())
        .register_uri_scheme_protocol("sb", |ctx, request| {
            handle_protocol(ctx.app_handle(), request)
        })
        .invoke_handler(tauri::generate_handler![
            startup_info,
            create_database,
            open_database,
            current_database,
            settings,
            save_settings,
            albums,
            album,
            home_photos,
            create_album,
            update_album,
            delete_album,
            add_photos,
            add_home_photos,
            set_cover,
            delete_photo,
            delete_home_photo,
            reorder_home_photos,
            export_database,
            reveal_database,
            create_gift
        ])
        .run(tauri::generate_context!())
        .expect("error while running Scrapbook Studio");
}
