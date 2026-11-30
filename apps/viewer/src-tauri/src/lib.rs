//! Scrapbook Viewer：只读打开 `.scrapbook`，通过自定义协议从数据库里取图片。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::http::{Request, Response};
use tauri::{AppHandle, Emitter, Manager, State};

use scrapbook_core::db as core_db;
use scrapbook_core::gift;
use scrapbook_core::models::{
    AlbumDetail, AlbumSummary, FontFamily, HomePhoto, MusicTrack, ScrapbookInfo, Settings,
};

#[derive(Default)]
pub struct ViewerState {
    db: Mutex<Option<DbSession>>,
}

struct DbSession {
    conn: rusqlite::Connection,
    #[allow(dead_code)]
    path: PathBuf,
    info: ScrapbookInfo,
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
    pub gift: bool,
}

fn to_err(error: impl std::fmt::Display) -> String {
    format!("{error:#}")
}

/// 礼品 exe：把内嵌数据库流式解到缓存目录，返回可以直接打开的数据库路径。
fn prepare_gift(app: &AppHandle) -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    prepare_gift_from(app, &exe)
}

fn prepare_gift_from(app: &AppHandle, exe: &Path) -> Option<PathBuf> {
    match gift::inspect_gift(exe) {
        Ok(Some(info)) => prepare_embedded_gift(app, exe, info),
        Ok(None) => prepare_bundled_gift(exe),
        Err(error) => {
            eprintln!("[gift] 读取礼品失败：{error:#}");
            None
        }
    }
}

/// macOS .app 礼品：数据库放在 Contents/Resources/gift.scrapbook；
/// 也兼容「文件夹里放一个阅读器 + gift.scrapbook」的 Windows 绿色礼品。
fn prepare_bundled_gift(exe: &Path) -> Option<PathBuf> {
    let dir = exe.parent()?;

    let sibling = dir.join("gift.scrapbook");
    if sibling.is_file() {
        return Some(sibling);
    }

    let contents = dir.parent()?;
    let resources = contents.join("Resources").join("gift.scrapbook");
    if resources.is_file() {
        return Some(resources);
    }

    let app = contents.parent()?;
    let folder = app.parent()?.join("gift.scrapbook");
    if folder.is_file() {
        return Some(folder);
    }

    None
}

fn prepare_embedded_gift(
    app: &AppHandle,
    exe: &Path,
    info: gift::GiftInfo,
) -> Option<PathBuf> {
    let cache_root = app.path().app_cache_dir().ok()?;
    let cache_dir = cache_root.join("gifts");
    fs::create_dir_all(&cache_dir).ok()?;
    let id: String = info
        .manifest
        .id
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .take(64)
        .collect();
    if id.is_empty() {
        return None;
    }
    let database = cache_dir.join(format!("{id}.scrapbook"));
    let valid = fs::metadata(&database)
        .map(|meta| meta.len() == info.database_len)
        .unwrap_or(false);
    if !valid {
        if let Err(error) = gift::copy_gift_database(exe, &info, &database) {
            eprintln!("[gift] 解出数据库失败：{error:#}");
            return None;
        }
    }

    if !info.icon.is_empty() {
        if let Ok(icon) = image::load_from_memory(&info.icon) {
            let rgba = icon.to_rgba8();
            let (width, height) = rgba.dimensions();
            let image = tauri::image::Image::new_owned(rgba.into_raw(), width, height);
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_icon(image);
            }
        }
    }
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_title(&format!("Scrapbook — {}", info.manifest.title));
    }
    Some(database)
}

#[tauri::command]
fn startup_info(app: AppHandle) -> StartupInfo {
    let gift_database = prepare_gift(&app);
    let gift = gift_database.is_some();
    let path = gift_database
        .map(|path| path.to_string_lossy().to_string())
        .or_else(|| find_db_arg(std::env::args()));
    let recent = if gift { Vec::new() } else { read_recent(&app) };
    StartupInfo {
        path,
        recent,
        gift,
    }
}

#[tauri::command]
fn open_database(
    path: String,
    gift: Option<bool>,
    app: AppHandle,
    state: State<'_, ViewerState>,
) -> Result<ScrapbookInfo, String> {
    let path_buf = PathBuf::from(&path);
    let conn = core_db::open_for_viewer(&path_buf).map_err(to_err)?;
    let info = core_db::db_info(&conn, &path_buf).map_err(to_err)?;

    {
        let mut guard = state.db.lock().map_err(|_| "数据库状态异常".to_string())?;
        *guard = Some(DbSession {
            conn,
            path: path_buf,
            info: info.clone(),
        });
    }

    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_title(&format!("Scrapbook — {}", info.title));
    }
    if gift != Some(true) {
        remember(&app, &info);
    }
    Ok(info)
}

#[tauri::command]
fn close_database(app: AppHandle, state: State<'_, ViewerState>) -> Result<(), String> {
    {
        let mut guard = state.db.lock().map_err(|_| "数据库状态异常".to_string())?;
        *guard = None;
    }
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_title("Scrapbook");
    }
    Ok(())
}

#[tauri::command]
fn current_database(state: State<'_, ViewerState>) -> Result<Option<ScrapbookInfo>, String> {
    let guard = state.db.lock().map_err(|_| "数据库状态异常".to_string())?;
    Ok(guard.as_ref().map(|session| session.info.clone()))
}

#[tauri::command]
fn settings(state: State<'_, ViewerState>) -> Result<Settings, String> {
    let guard = state.db.lock().map_err(|_| "数据库状态异常".to_string())?;
    let session = guard
        .as_ref()
        .ok_or_else(|| "还没有打开数据库".to_string())?;
    core_db::read_settings(&session.conn).map_err(to_err)
}

#[tauri::command]
fn albums(
    include_drafts: Option<bool>,
    state: State<'_, ViewerState>,
) -> Result<Vec<AlbumSummary>, String> {
    let guard = state.db.lock().map_err(|_| "数据库状态异常".to_string())?;
    let session = guard
        .as_ref()
        .ok_or_else(|| "还没有打开数据库".to_string())?;
    core_db::list_albums(&session.conn, include_drafts.unwrap_or(false)).map_err(to_err)
}

#[tauri::command]
fn album(
    slug: String,
    include_drafts: Option<bool>,
    state: State<'_, ViewerState>,
) -> Result<AlbumDetail, String> {
    let guard = state.db.lock().map_err(|_| "数据库状态异常".to_string())?;
    let session = guard
        .as_ref()
        .ok_or_else(|| "还没有打开数据库".to_string())?;
    core_db::get_album(&session.conn, &slug, include_drafts.unwrap_or(false)).map_err(to_err)
}

#[tauri::command]
fn home_photos(state: State<'_, ViewerState>) -> Result<Vec<HomePhoto>, String> {
    let guard = state.db.lock().map_err(|_| "数据库状态异常".to_string())?;
    let session = guard
        .as_ref()
        .ok_or_else(|| "还没有打开数据库".to_string())?;
    core_db::list_home_photos(&session.conn).map_err(to_err)
}

#[tauri::command]
fn fonts(state: State<'_, ViewerState>) -> Result<Vec<FontFamily>, String> {
    let guard = state.db.lock().map_err(|_| "数据库状态异常".to_string())?;
    let session = guard
        .as_ref()
        .ok_or_else(|| "还没有打开数据库".to_string())?;
    core_db::list_fonts(&session.conn).map_err(to_err)
}

#[tauri::command]
fn music(state: State<'_, ViewerState>) -> Result<Vec<MusicTrack>, String> {
    let guard = state.db.lock().map_err(|_| "数据库状态异常".to_string())?;
    let session = guard
        .as_ref()
        .ok_or_else(|| "还没有打开数据库".to_string())?;
    core_db::list_music(&session.conn).map_err(to_err)
}

#[tauri::command]
fn reveal_database(app: AppHandle, state: State<'_, ViewerState>) -> Result<(), String> {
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

// ---------------------------------------------------------------------------
// 图片协议：sb://localhost/img/<hash>/<size>（Windows 是 http://sb.localhost/...）
// ---------------------------------------------------------------------------

fn handle_protocol(app: &AppHandle, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
    let path = request.uri().path();
    if let Some(rest) = path.strip_prefix("/font/") {
        return handle_font(app, rest);
    }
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

    let state = app.state::<ViewerState>();
    let guard = match state.db.lock() {
        Ok(guard) => guard,
        Err(_) => return not_found(),
    };
    let Some(session) = guard.as_ref() else {
        return not_found();
    };
    match core_db::read_media(&session.conn, hash, size) {
        Ok((bytes, mime)) => Response::builder()
            .status(200)
            .header("Content-Type", mime)
            .header("Cache-Control", "public, max-age=31536000, immutable")
            .body(bytes)
            .unwrap_or_else(|_| not_found()),
        Err(_) => not_found(),
    }
}

/// 字体协议：sb://localhost/font/<face_id>。@font-face 跨源加载字体，必须带 CORS 头。
fn handle_font(app: &AppHandle, rest: &str) -> Response<Vec<u8>> {
    let Some(face_id) = rest
        .trim_end_matches('/')
        .parse::<i64>()
        .ok()
    else {
        return not_found();
    };

    let state = app.state::<ViewerState>();
    let guard = match state.db.lock() {
        Ok(guard) => guard,
        Err(_) => return not_found(),
    };
    let Some(session) = guard.as_ref() else {
        return not_found();
    };
    match core_db::read_font_face(&session.conn, face_id) {
        Ok(Some((bytes, format))) => Response::builder()
            .status(200)
            .header("Content-Type", font_mime(&format))
            .header("Access-Control-Allow-Origin", "*")
            .header("Cross-Origin-Resource-Policy", "cross-origin")
            .header("Cache-Control", "public, max-age=31536000, immutable")
            .body(bytes)
            .unwrap_or_else(|_| not_found()),
        _ => not_found(),
    }
}

fn font_mime(format: &str) -> &'static str {
    match format {
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        _ => "application/octet-stream",
    }
}

fn not_found() -> Response<Vec<u8>> {
    Response::builder()
        .status(404)
        .body(Vec::new())
        .unwrap_or_else(|_| Response::new(Vec::new()))
}

// ---------------------------------------------------------------------------
// 最近打开
// ---------------------------------------------------------------------------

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
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            if let Some(path) = find_db_arg(argv.clone()) {
                let _ = app.emit("open-database", path);
                return;
            }
            if let Some(exe) = argv.first() {
                if let Some(database) = prepare_gift_from(app, Path::new(exe)) {
                    let _ = app.emit("open-gift", database.to_string_lossy().to_string());
                }
            }
        }))
        .manage(ViewerState::default())
        .register_uri_scheme_protocol("sb", |ctx, request| {
            handle_protocol(ctx.app_handle(), request)
        })
        .invoke_handler(tauri::generate_handler![
            startup_info,
            open_database,
            close_database,
            current_database,
            settings,
            albums,
            album,
            home_photos,
            fonts,
            music,
            reveal_database
        ])
        .build(tauri::generate_context!())
        .expect("error while building Scrapbook");

    app.run(|_app_handle, _event| {
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Opened { urls } = _event {
            for url in urls {
                let Ok(path) = url.to_file_path() else {
                    continue;
                };
                let is_database = path
                    .extension()
                    .and_then(|value| value.to_str())
                    .map(|value| value.eq_ignore_ascii_case("scrapbook"))
                    .unwrap_or(false);
                if is_database {
                    let _ = _app_handle.emit("open-database", path.to_string_lossy().to_string());
                }
            }
        }
    });
}
