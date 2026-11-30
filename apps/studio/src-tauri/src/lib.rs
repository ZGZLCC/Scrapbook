//! Scrapbook Studio：读写 `.scrapbook` 数据库。
//! 图片通过自定义协议从数据库里取，前端不需要知道文件路径。

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use tauri::http::{Request, Response};
use tauri::{AppHandle, Manager, State};

use scrapbook_core::db as core_db;
use scrapbook_core::images::{process_media, ProcessOptions};
use scrapbook_core::models::{
    AlbumDetail, AlbumDraft, AlbumSummary, FontFamily, HomePhoto, MusicTrack, Photo, ScrapbookInfo,
    Settings,
};

mod gift_build;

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
pub struct AddMusicResult {
    pub added: Vec<MusicTrack>,
    pub errors: Vec<String>,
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

/// Windows 安装包里内置 ffmpeg.exe；开发时用 src-tauri/resources。
fn prepare_media_tools(app: &AppHandle) {
    if std::env::var_os("SCRAPBOOK_FFMPEG").is_some() {
        return;
    }
    let mut candidates = Vec::new();
    if let Ok(resource) = app.path().resource_dir() {
        candidates.push(resource.join("ffmpeg.exe"));
        candidates.push(resource.join("resources").join("ffmpeg.exe"));
        candidates.push(resource.join("ffmpeg"));
        candidates.push(resource.join("resources").join("ffmpeg"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("ffmpeg.exe"));
            candidates.push(dir.join("resources").join("ffmpeg.exe"));
            candidates.push(dir.join("ffmpeg"));
        }
    }
    #[cfg(debug_assertions)]
    {
        candidates.push(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("resources")
                .join("ffmpeg.exe"),
        );
    }
    if let Some(path) = candidates.into_iter().find(|path| path.is_file()) {
        std::env::set_var("SCRAPBOOK_FFMPEG", path);
    }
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

// ---------------------------------------------------------------------------
// 字体
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FontFaceInput {
    pub weight: Option<String>,
    pub style: Option<String>,
    pub unicode_range: Option<String>,
    pub format: String,
    /// base64；内置字体从 Studio 前端资源读出来再送进来
    pub data: String,
}

fn font_format(extension: &str) -> Option<&'static str> {
    match extension.to_ascii_lowercase().as_str() {
        "woff2" => Some("woff2"),
        "woff" => Some("woff"),
        "ttf" => Some("ttf"),
        "otf" => Some("otf"),
        _ => None,
    }
}

#[tauri::command]
fn fonts(state: State<'_, StudioState>) -> Result<Vec<FontFamily>, String> {
    with_session(&state, |session| {
        core_db::list_fonts(&session.conn).map_err(to_err)
    })
}

#[tauri::command]
fn fonts_seeded(state: State<'_, StudioState>) -> Result<bool, String> {
    with_session(&state, |session| {
        core_db::fonts_seeded(&session.conn).map_err(to_err)
    })
}

#[tauri::command]
fn mark_fonts_seeded(state: State<'_, StudioState>) -> Result<(), String> {
    with_session(&state, |session| {
        core_db::mark_fonts_seeded(&session.conn).map_err(to_err)
    })
}

#[tauri::command]
fn import_font(path: String, state: State<'_, StudioState>) -> Result<(), String> {
    let path = PathBuf::from(&path);
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .and_then(font_format)
        .ok_or_else(|| "只支持 .ttf / .otf / .woff / .woff2 字体".to_string())?;
    let data = fs::read(&path).map_err(|error| format!("读取字体失败：{error}"))?;
    if data.is_empty() {
        return Err("字体文件是空的".into());
    }
    if data.len() > 40 * 1024 * 1024 {
        return Err("字体文件太大（最大 40 MB）".into());
    }
    let label = path
        .file_stem()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| "导入字体".into());

    with_session(&state, |session| {
        let font_id = core_db::create_font(&session.conn, &label, "imported").map_err(to_err)?;
        match core_db::add_font_face(&session.conn, font_id, "400", "normal", "", extension, &data) {
            Ok(_) => Ok(()),
            Err(error) => {
                let _ = core_db::delete_font(&session.conn, font_id);
                Err(to_err(error))
            }
        }
    })
}

fn decode_faces(
    faces: Vec<FontFaceInput>,
) -> Result<Vec<(String, String, String, &'static str, Vec<u8>)>, String> {
    use base64::Engine as _;

    let mut decoded = Vec::with_capacity(faces.len());
    let mut total = 0usize;
    for face in faces {
        let format =
            font_format(&face.format).ok_or_else(|| format!("未知字体格式：{}", face.format))?;
        let data = base64::engine::general_purpose::STANDARD
            .decode(face.data.as_bytes())
            .map_err(|_| "字体数据解码失败".to_string())?;
        if data.is_empty() {
            return Err("字体分片是空的".into());
        }
        total += data.len();
        if total > 32 * 1024 * 1024 {
            return Err("单批字体太大".into());
        }
        decoded.push((
            face.weight.unwrap_or_else(|| "400".into()),
            face.style.unwrap_or_else(|| "normal".into()),
            face.unicode_range.unwrap_or_default(),
            format,
            data,
        ));
    }
    Ok(decoded)
}

#[tauri::command]
fn create_font(
    label: String,
    source: Option<String>,
    state: State<'_, StudioState>,
) -> Result<i64, String> {
    let source = match source.as_deref() {
        Some("builtin") => "builtin",
        _ => "imported",
    };
    with_session(&state, |session| {
        core_db::create_font(&session.conn, &label, source).map_err(to_err)
    })
}

/// 分片上传：一个中文字体可能有几百个 unicode-range 切片，分批送进 IPC 更稳。
#[tauri::command]
fn add_font_faces(
    font_id: i64,
    faces: Vec<FontFaceInput>,
    state: State<'_, StudioState>,
) -> Result<(), String> {
    let decoded = decode_faces(faces)?;
    with_session(&state, |session| {
        let tx = session.conn.unchecked_transaction().map_err(to_err)?;
        for (weight, style, unicode_range, format, data) in &decoded {
            core_db::add_font_face(
                &tx,
                font_id,
                weight,
                style,
                unicode_range,
                format,
                data,
            )
            .map_err(to_err)?;
        }
        tx.commit().map_err(to_err)
    })
}

#[tauri::command]
fn delete_font(font_id: i64, state: State<'_, StudioState>) -> Result<(), String> {
    with_session(&state, |session| {
        core_db::delete_font(&session.conn, font_id).map_err(to_err)?;
        // 数据库里立刻清掉引用，避免导出 / 分享时留下指向已删字体的选择。
        let mut settings = core_db::read_settings(&session.conn).map_err(to_err)?;
        for slot in [
            &mut settings.fonts.serif,
            &mut settings.fonts.display,
            &mut settings.fonts.sans,
            &mut settings.fonts.mono,
        ] {
            if *slot == Some(font_id) {
                *slot = None;
            }
        }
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

// ---------------------------------------------------------------------------
// 背景音乐
// ---------------------------------------------------------------------------

#[tauri::command]
fn music(state: State<'_, StudioState>) -> Result<Vec<MusicTrack>, String> {
    with_session(&state, |session| {
        core_db::list_music(&session.conn).map_err(to_err)
    })
}

#[tauri::command]
fn add_music(paths: Vec<String>, state: State<'_, StudioState>) -> Result<AddMusicResult, String> {
    with_session(&state, |session| {
        let mut added = Vec::new();
        let mut errors = Vec::new();
        for path in paths {
            let path_buf = PathBuf::from(&path);
            let filename = path_buf
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            match process_media(&path_buf, &ProcessOptions::default()) {
                Ok(media) if media.kind == "audio" => {
                    match core_db::add_music(&mut session.conn, &filename, &media) {
                        Ok(track) => added.push(track),
                        Err(error) => errors.push(format!("{filename}: {error:#}")),
                    }
                }
                Ok(_) => errors.push(format!("{filename}: 背景音乐只支持音频文件")),
                Err(error) => errors.push(format!("{filename}: {error:#}")),
            }
        }
        Ok(AddMusicResult { added, errors })
    })
}

#[tauri::command]
fn delete_music(id: i64, state: State<'_, StudioState>) -> Result<(), String> {
    with_session(&state, |session| {
        core_db::delete_music(&mut session.conn, id).map_err(to_err)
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
    keep_original: Option<bool>,
    state: State<'_, StudioState>,
) -> Result<AddPhotosResult, String> {
    with_session(&state, |session| {
        let mut added = Vec::new();
        let mut errors = Vec::new();
        let options = ProcessOptions {
            keep_original: keep_original.unwrap_or(false),
            ..ProcessOptions::default()
        };
        for path in paths {
            let path_buf = PathBuf::from(&path);
            let filename = path_buf
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            match process_media(&path_buf, &options) {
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
    keep_original: Option<bool>,
    state: State<'_, StudioState>,
) -> Result<AddHomePhotosResult, String> {
    with_session(&state, |session| {
        let mut added = Vec::new();
        let mut errors = Vec::new();
        let options = ProcessOptions {
            keep_original: keep_original.unwrap_or(false),
            ..ProcessOptions::default()
        };
        for path in paths {
            let path_buf = PathBuf::from(&path);
            let filename = path_buf
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            match process_media(&path_buf, &options) {
                Ok(image) if image.kind == "image" => {
                    match core_db::add_home_photo(&mut session.conn, &filename, &image) {
                        Ok(photo) => added.push(photo),
                        Err(error) => errors.push(format!("{filename}: {error:#}")),
                    }
                }
                Ok(_) => errors.push(format!("{filename}: 首页只支持图片")),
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
fn export_database(
    destination: String,
    include_originals: Option<bool>,
    state: State<'_, StudioState>,
) -> Result<(), String> {
    with_session(&state, |session| {
        core_db::export_database(
            &session.conn,
            Path::new(&destination),
            include_originals.unwrap_or(false),
        )
        .map_err(to_err)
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

#[tauri::command]
fn create_gift(
    options: gift_build::GiftOptions,
    app: AppHandle,
    state: State<'_, StudioState>,
) -> Result<gift_build::GiftResult, String> {
    with_session(&state, |session| gift_build::create(&session.conn, &options, &app))
}

#[tauri::command]
fn gift_templates(app: AppHandle) -> gift_build::GiftTemplates {
    gift_build::templates(&app)
}

#[tauri::command]
fn gift_icon_preview(
    icon_path: Option<String>,
    state: State<'_, StudioState>,
) -> Result<Vec<u8>, String> {
    with_session(&state, |session| {
        gift_build::preview(&session.conn, icon_path.as_deref()).map_err(to_err)
    })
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

    let state = app.state::<StudioState>();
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
    let Some(face_id) = rest.trim_end_matches('/').parse::<i64>().ok() else {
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
        .setup(|app| {
            prepare_media_tools(app.handle());
            Ok(())
        })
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
            fonts,
            fonts_seeded,
            mark_fonts_seeded,
            import_font,
            create_font,
            add_font_faces,
            delete_font,
            albums,
            album,
            home_photos,
            music,
            add_music,
            delete_music,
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
            create_gift,
            gift_templates,
            gift_icon_preview
        ])
        .run(tauri::generate_context!())
        .expect("error while running Scrapbook Studio");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_font_face_batches() {
        let faces = vec![FontFaceInput {
            weight: Some("700".into()),
            style: None,
            unicode_range: Some("U+4E00-9FFF".into()),
            format: "woff2".into(),
            data: "QUJD".into(), // "ABC"
        }];
        let decoded = decode_faces(faces).unwrap();
        assert_eq!(decoded.len(), 1);
        assert_eq!(decoded[0].0, "700");
        assert_eq!(decoded[0].1, "normal");
        assert_eq!(decoded[0].2, "U+4E00-9FFF");
        assert_eq!(decoded[0].3, "woff2");
        assert_eq!(decoded[0].4, b"ABC");
    }

    #[test]
    fn rejects_unknown_font_formats() {
        let faces = vec![FontFaceInput {
            weight: None,
            style: None,
            unicode_range: None,
            format: "exe".into(),
            data: "QUJD".into(),
        }];
        assert!(decode_faces(faces).is_err());
    }
}