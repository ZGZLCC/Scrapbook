//! 单文件 SQLite 数据库：建库、读写、导出、图片读取。
//!
//! 设计原则：
//! - 图片以 BLOB 存在 `blobs` 表里，按 SHA-256 去重；`photos` / `home_photos` 只引用 hash。
//! - `settings` 只有一行，JSON 存整个站点的可见设置。
//! - 写库只发生在 Studio；Viewer 用 query_only 打开。

use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use chrono::Utc;
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use sha2::{Digest, Sha256};

use crate::images::ProcessedImage;
use crate::models::*;

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS settings (
    id   INTEGER PRIMARY KEY CHECK (id = 1),
    json TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS blobs (
    hash          TEXT PRIMARY KEY,
    mime          TEXT NOT NULL,
    kind          TEXT NOT NULL DEFAULT 'image',
    width         INTEGER NOT NULL,
    height        INTEGER NOT NULL,
    full          BLOB NOT NULL,
    thumb         BLOB NOT NULL,
    preview       BLOB NOT NULL,
    color         TEXT NOT NULL DEFAULT '',
    original      BLOB,
    original_mime TEXT,
    duration      REAL
);

CREATE TABLE IF NOT EXISTS albums (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    slug          TEXT NOT NULL UNIQUE,
    title         TEXT NOT NULL,
    published_at  TEXT NOT NULL DEFAULT '',
    description   TEXT NOT NULL DEFAULT '',
    body          TEXT NOT NULL DEFAULT '',
    draft         INTEGER NOT NULL DEFAULT 0,
    pin_top       INTEGER NOT NULL DEFAULT 0,
    cover_hash    TEXT,
    cover_name    TEXT NOT NULL DEFAULT '',
    legacy_slug   TEXT NOT NULL DEFAULT '',
    extra_json    TEXT NOT NULL DEFAULT '{}',
    created_at    TEXT NOT NULL,
    updated_at    TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS photos (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    album_id   INTEGER NOT NULL REFERENCES albums(id) ON DELETE CASCADE,
    blob_hash  TEXT NOT NULL REFERENCES blobs(hash),
    filename   TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0,
    UNIQUE (album_id, filename)
);

CREATE TABLE IF NOT EXISTS home_photos (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    blob_hash  TEXT NOT NULL REFERENCES blobs(hash),
    filename   TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_albums_sort ON albums(pin_top DESC, published_at DESC);
CREATE INDEX IF NOT EXISTS idx_photos_album ON photos(album_id, sort_order);
CREATE INDEX IF NOT EXISTS idx_home_sort ON home_photos(sort_order);
"#;

/// 背景音乐表单独一份，建库和旧库迁移共用。
const MUSIC_SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS music (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    blob_hash  TEXT NOT NULL UNIQUE REFERENCES blobs(hash),
    filename   TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_music_sort ON music(sort_order);
"#;

/// 字体表单独一份，建库和旧库迁移共用。
const FONTS_SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS fonts (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    label      TEXT NOT NULL,
    source     TEXT NOT NULL DEFAULT 'imported',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS font_faces (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    font_id       INTEGER NOT NULL REFERENCES fonts(id) ON DELETE CASCADE,
    weight        TEXT NOT NULL DEFAULT '400',
    style         TEXT NOT NULL DEFAULT 'normal',
    unicode_range TEXT NOT NULL DEFAULT '',
    format        TEXT NOT NULL DEFAULT 'woff2',
    size          INTEGER NOT NULL DEFAULT 0,
    data          BLOB NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_font_faces_font ON font_faces(font_id);
"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DbMode {
    Studio,
    Viewer,
}

pub fn now() -> String {
    Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

pub fn validate_slug(slug: &str) -> Result<()> {
    let slug = slug.trim();
    if slug.is_empty() {
        bail!("页面名不能为空");
    }
    if slug.len() > 200 || slug.contains("..") || slug.contains('\\') || slug.starts_with('/') {
        bail!("页面名不能包含 ..、\\ 或以 / 开头");
    }
    if slug.chars().any(|ch| ch.is_control()) {
        bail!("页面名包含控制字符");
    }
    Ok(())
}

/// 新建数据库，写入 schema 与默认设置。
pub fn create_database(path: &Path) -> Result<Connection> {
    if path.exists() {
        bail!("数据库已存在：{}", path.display());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).with_context(|| format!("创建目录失败：{}", parent.display()))?;
    }

    let conn = Connection::open(path).with_context(|| format!("无法创建数据库：{}", path.display()))?;
    conn.busy_timeout(Duration::from_secs(5))?;
    // page_size 必须在建表前设置
    conn.execute_batch("PRAGMA page_size = 8192;")?;
    let _ = conn.query_row("PRAGMA journal_mode = WAL", [], |row| row.get::<_, String>(0));
    conn.execute_batch("PRAGMA synchronous = NORMAL; PRAGMA foreign_keys = ON;")?;
    conn.execute_batch(SCHEMA)?;
    conn.execute_batch(FONTS_SCHEMA)?;
    conn.execute_batch(MUSIC_SCHEMA)?;
    conn.pragma_update(None, "application_id", APPLICATION_ID)?;
    conn.pragma_update(None, "user_version", SCHEMA_VERSION)?;

    let timestamp = now();
    conn.execute(
        "INSERT INTO meta(key, value) VALUES ('schema_version', ?1), ('app_version', ?2), ('created_at', ?3), ('updated_at', ?4)",
        params![SCHEMA_VERSION.to_string(), env!("CARGO_PKG_VERSION"), timestamp, timestamp],
    )?;
    let settings = Settings::default();
    conn.execute(
        "INSERT INTO settings(id, json) VALUES (1, ?1)",
        params![serde_json::to_string(&settings)?],
    )?;
    Ok(conn)
}

/// 打开数据库。Viewer 优先只读；需要迁移旧库时会短暂以读写方式打开。
pub fn open_database(path: &Path, mode: DbMode) -> Result<Connection> {
    if !path.is_file() {
        bail!("数据库不存在：{}", path.display());
    }

    let conn = match mode {
        DbMode::Studio => {
            let conn = Connection::open_with_flags(
                path,
                OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
            )
            .with_context(|| format!("无法打开数据库：{}", path.display()))?;
            conn.busy_timeout(Duration::from_secs(5))?;
            let _ = conn.query_row("PRAGMA journal_mode = WAL", [], |row| row.get::<_, String>(0));
            conn.execute_batch("PRAGMA synchronous = NORMAL; PRAGMA foreign_keys = ON;")?;
            conn
        }
        DbMode::Viewer => open_viewer_connection(path)?,
    };

    migrate(&conn)?;
    validate(&conn)?;

    if mode == DbMode::Viewer {
        conn.execute_batch("PRAGMA query_only = ON;")?;
    }
    Ok(conn)
}

pub fn open_for_viewer(path: &Path) -> Result<Connection> {
    open_database(path, DbMode::Viewer)
}

fn open_viewer_connection(path: &Path) -> Result<Connection> {
    // 先尝试读写：旧库需要迁移。失败再退回只读。
    match Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    ) {
        Ok(conn) => {
            conn.busy_timeout(Duration::from_secs(5))?;
            Ok(conn)
        }
        Err(_) => {
            let conn = Connection::open_with_flags(
                path,
                OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
            )
            .with_context(|| format!("无法打开数据库：{}", path.display()))?;
            conn.busy_timeout(Duration::from_secs(5))?;
            Ok(conn)
        }
    }
}

fn migrate(conn: &Connection) -> Result<()> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version == 0 {
        bail!("这不是 Scrapbook 数据库");
    }
    if version < 2 {
        conn.execute_batch(
            "ALTER TABLE blobs ADD COLUMN kind TEXT NOT NULL DEFAULT 'image';
             ALTER TABLE blobs ADD COLUMN original BLOB;
             ALTER TABLE blobs ADD COLUMN original_mime TEXT;
             ALTER TABLE blobs ADD COLUMN duration REAL;
             PRAGMA user_version = 2;",
        )
        .context("升级旧数据库失败；如果数据库在只读位置，请先用新版 Studio 打开一次")?;
    }
    if version < 3 {
        conn.execute_batch(FONTS_SCHEMA)
            .context("创建字体表失败；如果数据库在只读位置，请先用新版 Studio 打开一次")?;
        conn.pragma_update(None, "user_version", 3)?;
    }
    if version < 4 {
        conn.execute_batch(MUSIC_SCHEMA)
            .context("创建音乐表失败；如果数据库在只读位置，请先用新版 Studio 打开一次")?;
        conn.pragma_update(None, "user_version", 4)?;
    }
    Ok(())
}

fn validate(conn: &Connection) -> Result<()> {
    let app_id: i64 = conn.query_row("PRAGMA application_id", [], |row| row.get(0))?;
    if app_id != APPLICATION_ID {
        bail!("这不是 Scrapbook 数据库");
    }
    let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version == 0 {
        bail!("这不是 Scrapbook 数据库");
    }
    if version > SCHEMA_VERSION {
        bail!("数据库版本较新（v{version}），请升级 Scrapbook 后再打开");
    }
    let check: String = conn.query_row("PRAGMA quick_check", [], |row| row.get(0))?;
    if check != "ok" {
        bail!("数据库可能已损坏：{check}");
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 设置
// ---------------------------------------------------------------------------

pub fn read_settings(conn: &Connection) -> Result<Settings> {
    let json: String = conn.query_row("SELECT json FROM settings WHERE id = 1", [], |row| row.get(0))?;
    Ok(serde_json::from_str(&json).unwrap_or_default())
}

pub fn write_settings(conn: &Connection, settings: &Settings) -> Result<()> {
    let json = serde_json::to_string(settings)?;
    conn.execute("UPDATE settings SET json = ?1 WHERE id = 1", params![json])?;
    touch(conn)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// 字体
// ---------------------------------------------------------------------------

pub fn list_fonts(conn: &Connection) -> Result<Vec<FontFamily>> {
    let mut stmt = conn.prepare("SELECT id, label, source FROM fonts ORDER BY id ASC")?;
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
        ))
    })?;

    let mut families = Vec::new();
    for row in rows {
        let (id, label, source) = row?;
        let mut face_stmt = conn.prepare(
            "SELECT id, weight, style, unicode_range, format, size
             FROM font_faces WHERE font_id = ?1 ORDER BY id ASC",
        )?;
        let faces = face_stmt
            .query_map(params![id], |row| {
                Ok(FontFaceInfo {
                    id: row.get(0)?,
                    weight: row.get(1)?,
                    style: row.get(2)?,
                    unicode_range: row.get(3)?,
                    format: row.get(4)?,
                    size: row.get(5)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        families.push(FontFamily {
            id,
            label,
            source,
            faces,
        });
    }
    Ok(families)
}

pub fn create_font(conn: &Connection, label: &str, source: &str) -> Result<i64> {
    let label = label.trim();
    if label.is_empty() {
        bail!("字体名称不能为空");
    }
    let timestamp = now();
    conn.execute(
        "INSERT INTO fonts(label, source, created_at, updated_at) VALUES (?1, ?2, ?3, ?3)",
        params![label, source, timestamp],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn add_font_face(
    conn: &Connection,
    font_id: i64,
    weight: &str,
    style: &str,
    unicode_range: &str,
    format: &str,
    data: &[u8],
) -> Result<i64> {
    if data.is_empty() {
        bail!("字体文件是空的");
    }
    conn.execute(
        "INSERT INTO font_faces(font_id, weight, style, unicode_range, format, size, data)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            font_id,
            weight,
            style,
            unicode_range,
            format,
            data.len() as i64,
            data
        ],
    )?;
    conn.execute(
        "UPDATE fonts SET updated_at = ?1 WHERE id = ?2",
        params![now(), font_id],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn delete_font(conn: &Connection, font_id: i64) -> Result<()> {
    conn.execute("DELETE FROM fonts WHERE id = ?1", params![font_id])?;
    touch(conn)?;
    Ok(())
}

/// 读取一个字体分片，返回 (bytes, format)。
pub fn read_font_face(conn: &Connection, face_id: i64) -> Result<Option<(Vec<u8>, String)>> {
    conn.query_row(
        "SELECT data, format FROM font_faces WHERE id = ?1",
        params![face_id],
        |row| Ok((row.get::<_, Vec<u8>>(0)?, row.get::<_, String>(1)?)),
    )
    .optional()
    .map_err(Into::into)
}

/// 默认字体是否已经处理过。处理过之后用户删掉字体也不会再自动补回。
pub fn fonts_seeded(conn: &Connection) -> Result<bool> {
    Ok(conn
        .query_row(
            "SELECT value FROM meta WHERE key = 'fonts_seeded'",
            [],
            |row| row.get::<_, String>(0),
        )
        .optional()?
        .as_deref()
        == Some("1"))
}

pub fn mark_fonts_seeded(conn: &Connection) -> Result<()> {
    conn.execute(
        "INSERT INTO meta(key, value) VALUES ('fonts_seeded', '1')
         ON CONFLICT(key) DO UPDATE SET value = '1'",
        [],
    )?;
    touch(conn)?;
    Ok(())
}

fn touch(conn: &Connection) -> Result<()> {
    conn.execute(
        "UPDATE meta SET value = ?1 WHERE key = 'updated_at'",
        params![now()],
    )?;
    Ok(())
}

fn meta_value(conn: &Connection, key: &str) -> Result<String> {
    Ok(conn
        .query_row("SELECT value FROM meta WHERE key = ?1", params![key], |row| row.get(0))
        .optional()?
        .unwrap_or_default())
}

// ---------------------------------------------------------------------------
// 背景音乐
// ---------------------------------------------------------------------------

pub fn list_music(conn: &Connection) -> Result<Vec<MusicTrack>> {
    let mut stmt = conn.prepare(
        r#"
        SELECT m.id, m.filename, m.blob_hash, b.mime, b.duration, length(b.full)
        FROM music m JOIN blobs b ON b.hash = m.blob_hash
        ORDER BY m.sort_order ASC, m.id ASC
        "#,
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(MusicTrack {
            id: row.get(0)?,
            filename: row.get(1)?,
            blob_hash: row.get(2)?,
            mime: row.get(3)?,
            duration: row.get(4)?,
            size: row.get(5)?,
        })
    })?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(Into::into)
}

/// 加一首背景音乐。音频会压缩后存进 `blobs`，同一段音频只存一份。
pub fn add_music(
    conn: &mut Connection,
    filename: &str,
    image: &ProcessedImage,
) -> Result<MusicTrack> {
    if image.kind != "audio" {
        bail!("背景音乐只支持音频文件");
    }
    let tx = conn.transaction()?;
    insert_blob(&tx, image)?;

    if let Some((id, existing_name)) = tx
        .query_row(
            "SELECT id, filename FROM music WHERE blob_hash = ?1",
            params![image.hash],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)),
        )
        .optional()?
    {
        tx.rollback()?;
        return Ok(MusicTrack {
            id,
            filename: existing_name,
            blob_hash: image.hash.clone(),
            mime: image.mime.clone(),
            duration: image.duration,
            size: image.full.len() as i64,
        });
    }

    let sort_order: i64 = tx
        .query_row(
            "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM music",
            [],
            |row| row.get(0),
        )
        .unwrap_or(0);
    tx.execute(
        "INSERT INTO music(blob_hash, filename, sort_order) VALUES (?1, ?2, ?3)",
        params![image.hash, filename, sort_order],
    )?;
    let id = tx.last_insert_rowid();
    tx.commit()?;
    touch(conn)?;

    Ok(MusicTrack {
        id,
        filename: filename.to_string(),
        blob_hash: image.hash.clone(),
        mime: image.mime.clone(),
        duration: image.duration,
        size: image.full.len() as i64,
    })
}

pub fn delete_music(conn: &mut Connection, id: i64) -> Result<()> {
    let tx = conn.transaction()?;
    let affected = tx.execute("DELETE FROM music WHERE id = ?1", params![id])?;
    if affected == 0 {
        bail!("音乐不存在：{id}");
    }
    tx.commit()?;

    // 固定播放的曲目被删掉时清掉引用，阅读器会回退到第一首。
    let mut settings = read_settings(conn)?;
    if settings.music.fixed_id == Some(id) {
        settings.music.fixed_id = None;
        write_settings(conn, &settings)?;
    }
    gc_blobs(conn)?;
    touch(conn)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// 页面
// ---------------------------------------------------------------------------

pub fn list_albums(conn: &Connection, include_drafts: bool) -> Result<Vec<AlbumSummary>> {
    let filter = if include_drafts { "" } else { "WHERE a.draft = 0" };
    let sql = format!(
        r#"
        SELECT a.id, a.slug, a.title, a.published_at, a.description, a.draft, a.pin_top,
               a.cover_hash, a.cover_name, a.updated_at, a.body,
               (SELECT COUNT(*) FROM photos p WHERE p.album_id = a.id) AS photo_count,
               a.legacy_slug, a.extra_json,
               (SELECT width FROM blobs b WHERE b.hash = a.cover_hash) AS cover_width,
               (SELECT height FROM blobs b WHERE b.hash = a.cover_hash) AS cover_height
        FROM albums a
        {filter}
        ORDER BY a.pin_top DESC,
                 CASE WHEN a.published_at = '' THEN 1 ELSE 0 END,
                 a.published_at DESC,
                 a.title COLLATE NOCASE
        "#
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([], |row| {
        let body: String = row.get(10)?;
        let refs = body_image_refs(&body);
        let unique_refs = refs.iter().collect::<HashSet<_>>().len();
        Ok(AlbumSummary {
            id: row.get(0)?,
            slug: row.get(1)?,
            title: row.get(2)?,
            published_at: row.get(3)?,
            description: row.get(4)?,
            draft: row.get::<_, i64>(5)? != 0,
            pin_top: row.get(6)?,
            cover_hash: row.get(7)?,
            cover_name: row.get(8)?,
            updated_at: row.get(9)?,
            photo_count: row.get(11)?,
            ref_count: unique_refs as i64,
            excerpt: plain_excerpt(&body, 90),
            legacy_slug: row.get(12)?,
            extra_json: row.get(13)?,
            cover_width: row.get(14)?,
            cover_height: row.get(15)?,
        })
    })?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(Into::into)
}

pub fn get_album(conn: &Connection, slug: &str, include_drafts: bool) -> Result<AlbumDetail> {
    let row = conn
        .query_row(
            r#"
            SELECT a.id, a.slug, a.title, a.published_at, a.description, a.draft, a.pin_top,
                   a.cover_hash, a.cover_name, a.updated_at, a.body,
                   (SELECT COUNT(*) FROM photos p WHERE p.album_id = a.id) AS photo_count,
                   a.legacy_slug, a.extra_json,
                   (SELECT width FROM blobs b WHERE b.hash = a.cover_hash) AS cover_width,
                   (SELECT height FROM blobs b WHERE b.hash = a.cover_hash) AS cover_height
            FROM albums a WHERE a.slug = ?1
            "#,
            params![slug],
            |row| {
                let body: String = row.get(10)?;
                Ok((
                    AlbumSummary {
                        id: row.get(0)?,
                        slug: row.get(1)?,
                        title: row.get(2)?,
                        published_at: row.get(3)?,
                        description: row.get(4)?,
                        draft: row.get::<_, i64>(5)? != 0,
                        pin_top: row.get(6)?,
                        cover_hash: row.get(7)?,
                        cover_name: row.get(8)?,
                        updated_at: row.get(9)?,
                        photo_count: row.get(11)?,
                        ref_count: 0,
                        excerpt: plain_excerpt(&body, 90),
                        legacy_slug: row.get(12)?,
                        extra_json: row.get(13)?,
                        cover_width: row.get(14)?,
                        cover_height: row.get(15)?,
                    },
                    body,
                ))
            },
        )
        .optional()?
        .with_context(|| format!("页面不存在：{slug}"))?;

    let (mut album, body) = row;
    if album.draft && !include_drafts {
        bail!("页面不存在：{slug}");
    }

    let refs = body_image_refs(&body);
    let ref_set: HashSet<&str> = refs.iter().map(String::as_str).collect();
    album.ref_count = ref_set.len() as i64;

    let mut stmt = conn.prepare(
        r#"
        SELECT p.id, p.filename, p.blob_hash, b.width, b.height, b.color,
               b.kind, b.mime, (b.original IS NOT NULL) AS has_original, b.duration
        FROM photos p JOIN blobs b ON b.hash = p.blob_hash
        WHERE p.album_id = ?1
        ORDER BY p.sort_order ASC, p.filename ASC
        "#,
    )?;
    let photos = stmt
        .query_map(params![album.id], |row| {
            let filename: String = row.get(1)?;
            Ok(Photo {
                used: ref_set.contains(filename.as_str()),
                id: row.get(0)?,
                filename,
                blob_hash: row.get(2)?,
                width: row.get(3)?,
                height: row.get(4)?,
                color: row.get(5)?,
                kind: row.get(6)?,
                mime: row.get(7)?,
                has_original: row.get::<_, i64>(8)? != 0,
                duration: row.get(9)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let (older, newer) = neighbours(conn, slug, include_drafts)?;

    Ok(AlbumDetail {
        album,
        body,
        photos,
        older,
        newer,
    })
}

fn neighbours(conn: &Connection, slug: &str, include_drafts: bool) -> Result<(Option<AlbumLink>, Option<AlbumLink>)> {
    let filter = if include_drafts { "" } else { "WHERE draft = 0" };
    let sql = format!(
        "SELECT slug, title FROM albums {filter} ORDER BY pin_top DESC, \
         CASE WHEN published_at = '' THEN 1 ELSE 0 END, published_at DESC, title COLLATE NOCASE"
    );
    let mut stmt = conn.prepare(&sql)?;
    let links = stmt
        .query_map([], |row| {
            Ok(AlbumLink {
                slug: row.get(0)?,
                title: row.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let Some(index) = links.iter().position(|link| link.slug == slug) else {
        return Ok((None, None));
    };
    let older = links.get(index + 1).cloned();
    let newer = if index > 0 {
        links.get(index - 1).cloned()
    } else {
        None
    };
    Ok((older, newer))
}

pub fn create_album(conn: &Connection, draft: &AlbumDraft) -> Result<()> {
    validate_slug(&draft.slug)?;
    let timestamp = now();
    let title = if draft.title.trim().is_empty() {
        draft.slug.clone()
    } else {
        draft.title.clone()
    };
    conn.execute(
        r#"
        INSERT INTO albums(slug, title, published_at, description, body, draft, pin_top,
                           cover_hash, cover_name, legacy_slug, extra_json, created_at, updated_at)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL, ?8, ?9, ?10, ?11, ?11)
        "#,
        params![
            draft.slug,
            title,
            draft.published_at,
            draft.description,
            draft.body,
            if draft.draft { 1 } else { 0 },
            draft.pin_top,
            draft.cover_name,
            draft.legacy_slug,
            if draft.extra_json.trim().is_empty() { "{}" } else { &draft.extra_json },
            timestamp,
        ],
    )
    .with_context(|| format!("页面「{}」已存在", draft.slug))?;
    sync_cover(conn, &draft.slug, &draft.cover_name)?;
    touch(conn)?;
    Ok(())
}

pub fn update_album(conn: &Connection, draft: &AlbumDraft) -> Result<()> {
    validate_slug(&draft.slug)?;
    let affected = conn.execute(
        r#"
        UPDATE albums SET
            title = ?2,
            published_at = ?3,
            description = ?4,
            body = ?5,
            draft = ?6,
            pin_top = ?7,
            cover_name = ?8,
            legacy_slug = ?9,
            extra_json = ?10,
            updated_at = ?11
        WHERE slug = ?1
        "#,
        params![
            draft.slug,
            draft.title,
            draft.published_at,
            draft.description,
            draft.body,
            if draft.draft { 1 } else { 0 },
            draft.pin_top,
            draft.cover_name,
            draft.legacy_slug,
            if draft.extra_json.trim().is_empty() { "{}" } else { &draft.extra_json },
            now(),
        ],
    )?;
    if affected == 0 {
        bail!("页面不存在：{}", draft.slug);
    }
    sync_cover(conn, &draft.slug, &draft.cover_name)?;
    touch(conn)?;
    Ok(())
}

fn sync_cover(conn: &Connection, slug: &str, cover_name: &str) -> Result<()> {
    if cover_name.trim().is_empty() {
        conn.execute(
            "UPDATE albums SET cover_hash = NULL WHERE slug = ?1",
            params![slug],
        )?;
        return Ok(());
    }
    let hash: Option<String> = conn
        .query_row(
            "SELECT p.blob_hash FROM photos p JOIN albums a ON a.id = p.album_id WHERE a.slug = ?1 AND p.filename = ?2",
            params![slug, cover_name],
            |row| row.get(0),
        )
        .optional()?;
    conn.execute(
        "UPDATE albums SET cover_hash = ?2 WHERE slug = ?1",
        params![slug, hash],
    )?;
    Ok(())
}

pub fn delete_album(conn: &Connection, slug: &str) -> Result<()> {
    let affected = conn.execute("DELETE FROM albums WHERE slug = ?1", params![slug])?;
    if affected == 0 {
        bail!("页面不存在：{slug}");
    }
    gc_blobs(conn)?;
    touch(conn)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// 照片
// ---------------------------------------------------------------------------

pub fn insert_blob(conn: &Connection, image: &ProcessedImage) -> Result<()> {
    conn.execute(
        "INSERT INTO blobs(hash, mime, kind, width, height, full, thumb, preview, color, original, original_mime, duration)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
         ON CONFLICT(hash) DO UPDATE SET
             original = COALESCE(blobs.original, excluded.original),
             original_mime = COALESCE(blobs.original_mime, excluded.original_mime)",
        params![
            image.hash,
            image.mime,
            image.kind,
            image.width as i64,
            image.height as i64,
            image.full,
            image.thumb,
            image.preview,
            image.color,
            image.original,
            image.original_mime,
            image.duration,
        ],
    )?;
    Ok(())
}

/// 导入用：在一个事务里写页面和它的全部照片。
pub fn insert_album_with_photos(
    conn: &mut Connection,
    draft: &AlbumDraft,
    photos: &[NewPhoto],
) -> Result<i64> {
    validate_slug(&draft.slug)?;
    let timestamp = now();
    let title = if draft.title.trim().is_empty() {
        draft.slug.clone()
    } else {
        draft.title.clone()
    };
    let tx = conn.transaction()?;
    let cover_hash = photos
        .iter()
        .find(|photo| photo.filename == draft.cover_name)
        .map(|photo| photo.blob_hash.clone())
        .or_else(|| photos.first().map(|photo| photo.blob_hash.clone()));

    tx.execute(
        r#"
        INSERT INTO albums(slug, title, published_at, description, body, draft, pin_top,
                           cover_hash, cover_name, legacy_slug, extra_json, created_at, updated_at)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?12)
        "#,
        params![
            draft.slug,
            title,
            draft.published_at,
            draft.description,
            draft.body,
            if draft.draft { 1 } else { 0 },
            draft.pin_top,
            cover_hash,
            if draft.cover_name.trim().is_empty() {
                photos.first().map(|photo| photo.filename.as_str()).unwrap_or("")
            } else {
                draft.cover_name.as_str()
            },
            draft.legacy_slug,
            if draft.extra_json.trim().is_empty() { "{}" } else { &draft.extra_json },
            timestamp,
        ],
    )?;
    let album_id = tx.last_insert_rowid();

    for (index, photo) in photos.iter().enumerate() {
        tx.execute(
            "INSERT INTO photos(album_id, blob_hash, filename, sort_order) VALUES (?1, ?2, ?3, ?4)",
            params![album_id, photo.blob_hash, photo.filename, index as i64],
        )?;
    }
    tx.commit()?;
    Ok(album_id)
}

pub fn add_photo(
    conn: &mut Connection,
    album_slug: &str,
    filename: &str,
    image: &ProcessedImage,
) -> Result<Photo> {
    let album_id: i64 = conn
        .query_row("SELECT id FROM albums WHERE slug = ?1", params![album_slug], |row| row.get(0))
        .optional()?
        .with_context(|| format!("页面不存在：{album_slug}"))?;

    let tx = conn.transaction()?;
    insert_blob(&tx, image)?;
    let sort_order: i64 = tx
        .query_row(
            "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM photos WHERE album_id = ?1",
            params![album_id],
            |row| row.get(0),
        )
        .unwrap_or(0);
    tx.execute(
        "INSERT INTO photos(album_id, blob_hash, filename, sort_order) VALUES (?1, ?2, ?3, ?4)",
        params![album_id, image.hash, filename, sort_order],
    )
    .with_context(|| format!("照片「{filename}」已存在"))?;
    let photo_id = tx.last_insert_rowid();

    // 没有封面时把第一张设成封面
    let has_cover: i64 = tx.query_row(
        "SELECT COUNT(*) FROM albums WHERE slug = ?1 AND cover_hash IS NOT NULL",
        params![album_slug],
        |row| row.get(0),
    )?;
    if has_cover == 0 {
        tx.execute(
            "UPDATE albums SET cover_hash = ?2, cover_name = ?3 WHERE slug = ?1",
            params![album_slug, image.hash, filename],
        )?;
    }
    tx.commit()?;
    touch(conn)?;

    Ok(Photo {
        id: photo_id,
        filename: filename.to_string(),
        blob_hash: image.hash.clone(),
        width: image.width,
        height: image.height,
        color: image.color.clone(),
        kind: image.kind.clone(),
        mime: image.mime.clone(),
        has_original: image.original.is_some(),
        duration: image.duration,
        used: false,
    })
}

pub fn delete_photo(conn: &mut Connection, album_slug: &str, filename: &str) -> Result<()> {
    let tx = conn.transaction()?;
    let album_id: i64 = tx
        .query_row("SELECT id FROM albums WHERE slug = ?1", params![album_slug], |row| row.get(0))
        .optional()?
        .with_context(|| format!("页面不存在：{album_slug}"))?;
    let affected = tx.execute(
        "DELETE FROM photos WHERE album_id = ?1 AND filename = ?2",
        params![album_id, filename],
    )?;
    if affected == 0 {
        bail!("照片不存在：{filename}");
    }
    let was_cover: i64 = tx.query_row(
        "SELECT COUNT(*) FROM albums WHERE slug = ?1 AND cover_name = ?2",
        params![album_slug, filename],
        |row| row.get(0),
    )?;
    if was_cover > 0 {
        let next: Option<(String, String)> = tx
            .query_row(
                "SELECT filename, blob_hash FROM photos WHERE album_id = ?1 ORDER BY sort_order ASC LIMIT 1",
                params![album_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        match next {
            Some((name, hash)) => {
                tx.execute(
                    "UPDATE albums SET cover_name = ?2, cover_hash = ?3 WHERE slug = ?1",
                    params![album_slug, name, hash],
                )?;
            }
            None => {
                tx.execute(
                    "UPDATE albums SET cover_name = '', cover_hash = NULL WHERE slug = ?1",
                    params![album_slug],
                )?;
            }
        }
    }
    tx.commit()?;
    gc_blobs(conn)?;
    touch(conn)?;
    Ok(())
}

pub fn set_cover(conn: &Connection, album_slug: &str, filename: &str) -> Result<()> {
    let hash: Option<String> = conn
        .query_row(
            "SELECT p.blob_hash FROM photos p JOIN albums a ON a.id = p.album_id WHERE a.slug = ?1 AND p.filename = ?2",
            params![album_slug, filename],
            |row| row.get(0),
        )
        .optional()?;
    let hash = hash.with_context(|| format!("照片不存在：{filename}"))?;
    conn.execute(
        "UPDATE albums SET cover_hash = ?2, cover_name = ?3 WHERE slug = ?1",
        params![album_slug, hash, filename],
    )?;
    touch(conn)?;
    Ok(())
}

pub fn gc_blobs(conn: &Connection) -> Result<()> {
    conn.execute(
        r#"
        DELETE FROM blobs
        WHERE hash NOT IN (SELECT blob_hash FROM photos)
          AND hash NOT IN (SELECT blob_hash FROM home_photos)
          AND hash NOT IN (SELECT blob_hash FROM music)
          AND hash NOT IN (SELECT cover_hash FROM albums WHERE cover_hash IS NOT NULL)
        "#,
        [],
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// 首页照片
// ---------------------------------------------------------------------------

pub fn list_home_photos(conn: &Connection) -> Result<Vec<HomePhoto>> {
    let mut stmt = conn.prepare(
        r#"
        SELECT h.id, h.filename, h.blob_hash, b.width, b.height, b.color
        FROM home_photos h JOIN blobs b ON b.hash = h.blob_hash
        ORDER BY h.sort_order ASC, h.id ASC
        "#,
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(HomePhoto {
            id: row.get(0)?,
            filename: row.get(1)?,
            blob_hash: row.get(2)?,
            width: row.get(3)?,
            height: row.get(4)?,
            color: row.get(5)?,
        })
    })?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(Into::into)
}

pub fn add_home_photo(
    conn: &mut Connection,
    filename: &str,
    image: &ProcessedImage,
) -> Result<HomePhoto> {
    let tx = conn.transaction()?;
    insert_blob(&tx, image)?;
    let existing: Option<i64> = tx
        .query_row(
            "SELECT id FROM home_photos WHERE blob_hash = ?1 LIMIT 1",
            params![image.hash],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(id) = existing {
        tx.rollback()?;
        return Ok(HomePhoto {
            id,
            filename: filename.to_string(),
            blob_hash: image.hash.clone(),
            width: image.width,
            height: image.height,
            color: image.color.clone(),
        });
    }
    let sort_order: i64 = tx
        .query_row("SELECT COALESCE(MAX(sort_order), -1) + 1 FROM home_photos", [], |row| row.get(0))
        .unwrap_or(0);
    tx.execute(
        "INSERT INTO home_photos(blob_hash, filename, sort_order) VALUES (?1, ?2, ?3)",
        params![image.hash, filename, sort_order],
    )?;
    let id = tx.last_insert_rowid();
    tx.commit()?;
    touch(conn)?;
    Ok(HomePhoto {
        id,
        filename: filename.to_string(),
        blob_hash: image.hash.clone(),
        width: image.width,
        height: image.height,
        color: image.color.clone(),
    })
}

pub fn delete_home_photo(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM home_photos WHERE id = ?1", params![id])?;
    gc_blobs(conn)?;
    touch(conn)?;
    Ok(())
}

pub fn reorder_home_photos(conn: &mut Connection, ids: &[i64]) -> Result<()> {
    let tx = conn.transaction()?;
    for (index, id) in ids.iter().enumerate() {
        tx.execute(
            "UPDATE home_photos SET sort_order = ?2 WHERE id = ?1",
            params![id, index as i64],
        )?;
    }
    tx.commit()?;
    touch(conn)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// 图片读取
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub enum ImageSize {
    Full,
    Thumb,
    Preview,
}

impl ImageSize {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "full" => Some(Self::Full),
            "thumb" => Some(Self::Thumb),
            "preview" => Some(Self::Preview),
            _ => None,
        }
    }
}

pub fn read_media(conn: &Connection, hash: &str, size: ImageSize) -> Result<(Vec<u8>, String)> {
    let sql = match size {
        ImageSize::Full => "SELECT full, mime FROM blobs WHERE hash = ?1",
        ImageSize::Thumb => "SELECT thumb, 'image/webp' FROM blobs WHERE hash = ?1",
        ImageSize::Preview => "SELECT preview, 'image/webp' FROM blobs WHERE hash = ?1",
    };
    let (bytes, mime): (Vec<u8>, String) = conn
        .query_row(sql, params![hash], |row| Ok((row.get(0)?, row.get(1)?)))
        .with_context(|| format!("媒体不存在：{hash}"))?;
    Ok((bytes, mime))
}

pub fn read_image(conn: &Connection, hash: &str, size: ImageSize) -> Result<Vec<u8>> {
    read_media(conn, hash, size).map(|(bytes, _)| bytes)
}

// ---------------------------------------------------------------------------
// 导出 / 信息
// ---------------------------------------------------------------------------

/// 生成一个干净的单文件副本（不含 -wal / -shm）。
/// include_originals=false 时会把副本里的原文件清掉，只保留压缩版。
pub fn export_database(conn: &Connection, destination: &Path, include_originals: bool) -> Result<()> {
    if destination.exists() {
        fs::remove_file(destination)
            .with_context(|| format!("无法覆盖：{}", destination.display()))?;
    }
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
    }
    let _ = conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
    conn.execute("VACUUM INTO ?1", params![destination.to_string_lossy().as_ref()])
        .with_context(|| format!("导出失败：{}", destination.display()))?;

    if !include_originals {
        let copy = Connection::open(destination)
            .with_context(|| format!("无法整理导出副本：{}", destination.display()))?;
        copy.execute_batch(
            "PRAGMA journal_mode = DELETE;
             UPDATE blobs SET original = NULL, original_mime = NULL;
             VACUUM;",
        )?;
    }
    Ok(())
}

pub fn db_info(conn: &Connection, path: &Path) -> Result<ScrapbookInfo> {
    let settings = read_settings(conn)?;
    let album_count: i64 = conn.query_row("SELECT COUNT(*) FROM albums WHERE draft = 0", [], |row| row.get(0))?;
    let draft_count: i64 = conn.query_row("SELECT COUNT(*) FROM albums WHERE draft = 1", [], |row| row.get(0))?;
    let photo_count: i64 = conn.query_row("SELECT COUNT(*) FROM photos", [], |row| row.get(0))?;
    let home_photo_count: i64 = conn.query_row("SELECT COUNT(*) FROM home_photos", [], |row| row.get(0))?;
    let size_bytes = fs::metadata(path).map(|meta| meta.len()).unwrap_or(0);
    Ok(ScrapbookInfo {
        path: path.to_string_lossy().to_string(),
        title: settings.title,
        subtitle: settings.subtitle,
        album_count,
        photo_count,
        draft_count,
        home_photo_count,
        size_bytes,
        created_at: meta_value(conn, "created_at")?,
        updated_at: meta_value(conn, "updated_at")?,
    })
}

// ---------------------------------------------------------------------------
// 正文里的图片引用
// ---------------------------------------------------------------------------

/// 从 Momo 风格正文里取 `![alt](./x.webp "title")` 的本地图片路径（去掉 `./`）。
/// 只做小扫描，不引入 markdown 解析器。
pub fn body_image_refs(body: &str) -> Vec<String> {
    let mut refs = Vec::new();
    let bytes = body.as_bytes();
    let mut index = 0usize;
    while index + 1 < bytes.len() {
        if bytes[index] == b'!' && bytes[index + 1] == b'[' {
            if let Some(close_rel) = body[index + 2..].find("](") {
                let url_start = index + 2 + close_rel + 2;
                if let Some(end_rel) = body[url_start..].find(')') {
                    let raw = body[url_start..url_start + end_rel].trim();
                    let candidate = if let Some(inner) = raw.strip_prefix('<') {
                        inner.split('>').next().unwrap_or("")
                    } else {
                        raw.split(|ch| ch == '"' || ch == '\'').next().unwrap_or(raw)
                    };
                    let url = candidate.trim();
                    if !url.is_empty()
                        && !url.starts_with("http://")
                        && !url.starts_with("https://")
                        && !url.starts_with("data:")
                    {
                        refs.push(normalize_ref(url));
                    }
                    index = url_start + end_rel + 1;
                    continue;
                }
            }
        }
        index += 1;
    }
    refs
}

pub fn normalize_ref(value: &str) -> String {
    let mut value = value.trim();
    while let Some(rest) = value.strip_prefix("./") {
        value = rest;
    }
    value.trim_start_matches('/').to_string()
}

/// 卡片摘要：去掉图片、collage 标记、标题符号和行内标记，只留一段纯文字。
pub fn plain_excerpt(body: &str, limit: usize) -> String {
    let mut text = String::new();
    for line in body.replace("\r\n", "\n").lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with(":::") || trimmed.starts_with("::quote") {
            continue;
        }
        let mut line_text = trimmed.to_string();
        // 去掉图片语法 ![alt](src "title")
        while let Some(start) = line_text.find("![") {
            let Some(close) = line_text[start..].find(')') else {
                break;
            };
            line_text.replace_range(start..start + close + 1, " ");
        }
        let line_text: String = line_text
            .trim_start_matches(|ch: char| {
                matches!(ch, '#' | '>' | '-' | '*' | '+' | '=' | '!' | '`' | '~' | ' ')
            })
            .chars()
            .filter(|ch| !matches!(ch, '*' | '_' | '`' | '~' | '='))
            .collect();
        if line_text.trim().is_empty() {
            continue;
        }
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(line_text.trim());
        if text.chars().count() > limit + 20 {
            break;
        }
    }
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() > limit {
        let mut short: String = collapsed.chars().take(limit).collect();
        short.push('…');
        short
    } else {
        collapsed
    }
}

/// 供 Studio 粗略判断正文是否变化（可用于 dirty 状态）。
pub fn body_fingerprint(body: &str) -> String {
    hex::encode(Sha256::digest(body.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_image() -> ProcessedImage {
        ProcessedImage {
            hash: "a".repeat(64),
            kind: "image".into(),
            mime: "image/webp".into(),
            width: 800,
            height: 600,
            full: vec![1, 2, 3],
            thumb: vec![4, 5],
            preview: vec![6],
            color: "#aabbcc".into(),
            original: None,
            original_mime: None,
            duration: None,
        }
    }

    fn draft() -> AlbumDraft {
        AlbumDraft {
            slug: "25-05-04".into(),
            title: "山东之旅".into(),
            published_at: "2025-05-04".into(),
            description: "海边".into(),
            body: "# 济南\n\n![照片](./001.webp)\n\n::quote[再见]\n".into(),
            draft: false,
            pin_top: 0,
            cover_name: "001.webp".into(),
            legacy_slug: "25-05-04".into(),
            extra_json: "{}".into(),
        }
    }

    #[test]
    fn extracts_local_image_refs() {
        let refs = body_image_refs(
            "![a](./001.webp \"说明\")\n![b](002.webp)\n![c](https://x.test/a.png)\n![d](../x/003.webp)\n![视频](./熊出没结尾.mp4)",
        );
        assert_eq!(
            refs,
            vec!["001.webp", "002.webp", "../x/003.webp", "熊出没结尾.mp4"]
        );
    }

    #[test]
    fn excerpt_ignores_markup() {
        let text = plain_excerpt("# 标题\n\n![照片](./001.webp)\n\n正文 **加粗**。", 20);
        assert!(text.contains("标题"));
        assert!(text.contains("正文"));
        assert!(!text.contains("001.webp"));
    }

    #[test]
    fn database_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("roundtrip.scrapbook");
        let mut conn = create_database(&path).unwrap();
        insert_blob(&conn, &fake_image()).unwrap();
        insert_album_with_photos(
            &mut conn,
            &draft(),
            &[NewPhoto {
                filename: "001.webp".into(),
                blob_hash: "a".repeat(64),
            }],
        )
        .unwrap();

        let albums = list_albums(&conn, false).unwrap();
        assert_eq!(albums.len(), 1);
        assert_eq!(albums[0].title, "山东之旅");
        assert_eq!(albums[0].ref_count, 1);

        let detail = get_album(&conn, "25-05-04", false).unwrap();
        assert_eq!(detail.photos.len(), 1);
        assert!(detail.photos[0].used);
        assert!(detail.body.contains("::quote"));

        let export = dir.path().join("export.scrapbook");
        export_database(&conn, &export, false).unwrap();
        let viewer = open_for_viewer(&export).unwrap();
        let info = db_info(&viewer, &export).unwrap();
        assert_eq!(info.album_count, 1);
        assert_eq!(info.photo_count, 1);
    }

    #[test]
    fn font_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("fonts.scrapbook");
        let conn = create_database(&path).unwrap();

        let font_id = create_font(&conn, "Test Font", "imported").unwrap();
        let face_id =
            add_font_face(&conn, font_id, "400", "normal", "", "woff2", &[1, 2, 3]).unwrap();

        let families = list_fonts(&conn).unwrap();
        assert_eq!(families.len(), 1);
        assert_eq!(families[0].label, "Test Font");
        assert_eq!(families[0].faces.len(), 1);

        let (bytes, format) = read_font_face(&conn, face_id).unwrap().unwrap();
        assert_eq!(bytes, vec![1, 2, 3]);
        assert_eq!(format, "woff2");

        let mut settings = read_settings(&conn).unwrap();
        settings.fonts.serif = Some(font_id);
        write_settings(&conn, &settings).unwrap();
        assert_eq!(read_settings(&conn).unwrap().fonts.serif, Some(font_id));

        delete_font(&conn, font_id).unwrap();
        assert!(list_fonts(&conn).unwrap().is_empty());
        assert!(read_font_face(&conn, face_id).unwrap().is_none());

        assert!(!fonts_seeded(&conn).unwrap());
        mark_fonts_seeded(&conn).unwrap();
        assert!(fonts_seeded(&conn).unwrap());
    }

    #[test]
    fn music_roundtrip_and_gc() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("music.scrapbook");
        let mut conn = create_database(&path).unwrap();
        let mut audio = fake_image();
        audio.hash = "b".repeat(64);
        audio.kind = "audio".into();
        audio.mime = "audio/mp4".into();
        audio.full = vec![7, 8, 9];
        audio.duration = Some(12.5);

        let track = add_music(&mut conn, "song.mp3", &audio).unwrap();
        let list = list_music(&conn).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].filename, "song.mp3");
        assert_eq!(list[0].size, 3);
        assert_eq!(list[0].duration, Some(12.5));

        // 同一段音频再添加时不会重复存，也不会多一行。
        let again = add_music(&mut conn, "copy.mp3", &audio).unwrap();
        assert_eq!(again.id, track.id);
        assert_eq!(list_music(&conn).unwrap().len(), 1);

        // GC 不能把音乐的 blob 清掉。
        gc_blobs(&conn).unwrap();
        assert!(read_media(&conn, &audio.hash, ImageSize::Full).is_ok());

        let mut settings = read_settings(&conn).unwrap();
        settings.music.mode = "fixed".into();
        settings.music.fixed_id = Some(track.id);
        write_settings(&conn, &settings).unwrap();

        delete_music(&mut conn, track.id).unwrap();
        assert!(list_music(&conn).unwrap().is_empty());
        assert_eq!(read_settings(&conn).unwrap().music.fixed_id, None);
        assert!(read_media(&conn, &audio.hash, ImageSize::Full).is_err());
    }

    #[test]
    fn migrates_v2_database_with_fonts_and_music_tables() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("old.scrapbook");
        {
            let conn = create_database(&path).unwrap();
            conn.execute_batch(
                "DROP TABLE font_faces; DROP TABLE fonts; DROP TABLE music; PRAGMA user_version = 2;",
            )
            .unwrap();
        }
        let conn = open_database(&path, DbMode::Studio).unwrap();
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, 4);
        assert!(list_fonts(&conn).unwrap().is_empty());
        assert!(list_music(&conn).unwrap().is_empty());
    }
}
