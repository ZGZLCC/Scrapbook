//! 数据库模型与设置。所有给前端的 JSON 都用 camelCase。

use serde::{Deserialize, Serialize};

/// SQLite 头里的 application_id：'SCRA'
pub const APPLICATION_ID: i64 = 0x5343_5241;
/// 当前 schema 版本。升级时在 db.rs 里按版本迁移。
pub const SCHEMA_VERSION: i64 = 4;

// ---------------------------------------------------------------------------
// 字体
// ---------------------------------------------------------------------------

/// 字体在版式里的四种用途。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FontSelection {
    pub serif: Option<i64>,
    pub display: Option<i64>,
    pub sans: Option<i64>,
    pub mono: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FontFaceInfo {
    pub id: i64,
    pub weight: String,
    pub style: String,
    pub unicode_range: String,
    pub format: String,
    pub size: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FontFamily {
    pub id: i64,
    pub label: String,
    /// builtin = Studio 自带；imported = 用户导入
    pub source: String,
    pub faces: Vec<FontFaceInfo>,
}

// ---------------------------------------------------------------------------
// 站点设置（每个数据库一套）
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub title: String,
    pub subtitle: String,
    pub description: String,
    pub hero: HeroSettings,
    pub wall: WallSettings,
    pub album: AlbumSettings,
    pub viewer: ViewerSettings,
    pub theme: ThemeSettings,
    pub fonts: FontSelection,
    pub music: MusicSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            title: "Scrapbook".into(),
            subtitle: String::new(),
            description: String::new(),
            hero: HeroSettings::default(),
            wall: WallSettings::default(),
            album: AlbumSettings::default(),
            viewer: ViewerSettings::default(),
            theme: ThemeSettings::default(),
            fonts: FontSelection::default(),
            music: MusicSettings::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HeroSettings {
    pub enable: bool,
    pub title: String,
    pub subtitle: String,
    /// 照片上压的黑色蒙版浓度 0-1
    pub mask: f64,
    /// carousel = 定时轮播；random = 随机轮播；fixed = 固定一张
    pub mode: String,
    /// 轮播间隔（秒）
    pub interval_secs: u32,
    /// fade = 淡入淡出；none = 直接切换
    pub transition: String,
    /// 淡入淡出时长（秒）
    pub fade_secs: f64,
    /// fixed 模式用的照片 hash；为空时用第一张首页照片
    pub fixed_hash: Option<String>,
}

impl Default for HeroSettings {
    fn default() -> Self {
        Self {
            enable: true,
            title: "追光者的 Scrapbook".into(),
            subtitle: "镜头下的生活".into(),
            mask: 0.45,
            mode: "carousel".into(),
            interval_secs: 8,
            transition: "fade".into(),
            fade_secs: 1.2,
            fixed_hash: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WallSettings {
    pub columns: u32,
    pub gap: u32,
    pub radius: u32,
    pub per_page: u32,
    /// natural = 封面按原图比例完整显示；crop = 统一比例自动裁剪
    pub cover_fit: String,
    pub show_date: bool,
    pub show_count: bool,
    pub show_description: bool,
    /// numbers | prevnext
    pub pager: String,
    /// newest | oldest
    pub sort: String,
    pub keyboard_paging: bool,
}

impl Default for WallSettings {
    fn default() -> Self {
        Self {
            columns: 3,
            gap: 20,
            radius: 15,
            per_page: 12,
            cover_fit: "natural".into(),
            show_date: true,
            show_count: true,
            show_description: true,
            pager: "numbers".into(),
            sort: "newest".into(),
            keyboard_paging: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AlbumSettings {
    pub gap: u32,
    pub radius: u32,
    /// zoom | index | none
    pub hover: String,
    pub show_count: bool,
}

impl Default for AlbumSettings {
    fn default() -> Self {
        Self {
            gap: 12,
            radius: 8,
            hover: "zoom".into(),
            show_count: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ViewerSettings {
    pub counter: bool,
    pub r#loop: bool,
    /// fly | fade | none
    pub animation: String,
    pub backdrop: f64,
    pub caption: bool,
    pub double_tap_zoom: bool,
}

impl Default for ViewerSettings {
    fn default() -> Self {
        Self {
            counter: true,
            r#loop: true,
            animation: "fly".into(),
            backdrop: 0.94,
            caption: false,
            double_tap_zoom: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ThemeSettings {
    /// system = 跟随系统；light / dark = 强制亮色 / 暗色
    pub mode: String,
    pub lqip: bool,
    pub aos: bool,
}

impl Default for ThemeSettings {
    fn default() -> Self {
        Self {
            mode: "system".into(),
            lqip: true,
            aos: true,
        }
    }
}

/// 背景音乐：曲目存在 `music` 表里，这里只记播放方式。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MusicSettings {
    /// sequential = 顺序循环；random = 随机；fixed = 固定一首
    pub mode: String,
    /// fixed 模式固定播放的曲目 id
    pub fixed_id: Option<i64>,
}

impl Default for MusicSettings {
    fn default() -> Self {
        Self {
            mode: "random".into(),
            fixed_id: None,
        }
    }
}

// ---------------------------------------------------------------------------
// 运行时模型
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumSummary {
    pub id: i64,
    pub slug: String,
    pub title: String,
    pub published_at: String,
    pub description: String,
    pub draft: bool,
    pub pin_top: i64,
    pub cover_hash: Option<String>,
    pub cover_name: String,
    pub cover_width: Option<u32>,
    pub cover_height: Option<u32>,
    /// 页面里实际存着的照片数
    pub photo_count: i64,
    /// 正文里引用到的照片数（卡片上显示的张数）
    pub ref_count: i64,
    /// 卡片上的一句话摘要
    pub excerpt: String,
    pub legacy_slug: String,
    pub extra_json: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumLink {
    pub slug: String,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Photo {
    pub id: i64,
    pub filename: String,
    pub blob_hash: String,
    pub width: u32,
    pub height: u32,
    pub color: String,
    /// image | video | audio
    pub kind: String,
    pub mime: String,
    pub has_original: bool,
    pub duration: Option<f64>,
    /// 正文里有没有引用这张照片
    pub used: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumDetail {
    pub album: AlbumSummary,
    pub body: String,
    pub photos: Vec<Photo>,
    pub older: Option<AlbumLink>,
    pub newer: Option<AlbumLink>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HomePhoto {
    pub id: i64,
    pub filename: String,
    pub blob_hash: String,
    pub width: u32,
    pub height: u32,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicTrack {
    pub id: i64,
    pub filename: String,
    pub blob_hash: String,
    pub mime: String,
    pub duration: Option<f64>,
    /// 数据库里压缩后音频的字节数
    pub size: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScrapbookInfo {
    pub path: String,
    pub title: String,
    pub subtitle: String,
    pub album_count: i64,
    pub photo_count: i64,
    pub draft_count: i64,
    pub home_photo_count: i64,
    pub size_bytes: u64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumDraft {
    pub slug: String,
    pub title: String,
    pub published_at: String,
    pub description: String,
    pub body: String,
    pub draft: bool,
    pub pin_top: i64,
    pub cover_name: String,
    pub legacy_slug: String,
    pub extra_json: String,
}

// ---------------------------------------------------------------------------
// 导入
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ImportPhase {
    Scanning,
    Images,
    Albums,
    Home,
    Done,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportProgress {
    pub phase: ImportPhase,
    pub message: String,
    pub current: u64,
    pub total: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MissingRef {
    pub album: String,
    pub file: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnreferencedPhoto {
    pub album: String,
    pub file: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub albums: u64,
    pub drafts: u64,
    pub photos: u64,
    pub home_photos: u64,
    pub blobs: u64,
    pub missing_refs: Vec<MissingRef>,
    pub unreferenced: Vec<UnreferencedPhoto>,
    pub skipped: Vec<String>,
    pub errors: Vec<String>,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewPhoto {
    pub filename: String,
    pub blob_hash: String,
}

/// 导入时从 Momo frontmatter 解析出来的字段。
#[derive(Debug, Clone, Default)]
pub struct ParsedFrontmatter {
    pub fields: Vec<(String, String)>,
    pub body: String,
}

impl ParsedFrontmatter {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// 不在已知字段里的 frontmatter，转成 JSON 对象，写回时不会丢。
    pub fn extra_json(&self, known: &[&str]) -> String {
        let mut map = serde_json::Map::new();
        for (key, value) in &self.fields {
            if !known.contains(&key.as_str()) {
                map.insert(key.clone(), serde_json::Value::String(value.clone()));
            }
        }
        serde_json::Value::Object(map).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_wall_json_without_cover_fit_defaults_to_natural() {
        let wall: WallSettings = serde_json::from_str(r#"{"columns":4}"#).unwrap();
        assert_eq!(wall.columns, 4);
        assert_eq!(wall.cover_fit, "natural");
        assert_eq!(wall.per_page, 12);
    }

    #[test]
    fn settings_serialize_cover_fit_for_the_viewer() {
        let json = serde_json::to_string(&Settings::default()).unwrap();
        assert!(json.contains(r#""coverFit":"natural""#));
        assert!(json.contains(r#""mode":"system""#));
    }

    #[test]
    fn old_theme_json_without_mode_defaults_to_system() {
        let theme: ThemeSettings = serde_json::from_str(r#"{"lqip":false}"#).unwrap();
        assert!(!theme.lqip);
        assert_eq!(theme.mode, "system");
    }

    #[test]
    fn old_settings_json_without_music_defaults_to_random() {
        let settings: Settings = serde_json::from_str(r#"{"title":"x"}"#).unwrap();
        assert_eq!(settings.music.mode, "random");
        assert_eq!(settings.music.fixed_id, None);
        let json = serde_json::to_string(&Settings::default()).unwrap();
        assert!(json.contains(r#""music":{"mode":"random","fixedId":null}"#));
    }
}
