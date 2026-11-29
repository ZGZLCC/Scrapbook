//! Scrapbook 的核心：单文件 SQLite 数据库、Momo 数据导入、图片管线与导出。
//!
//! 两个 Tauri 应用（Studio / Viewer）都只依赖这一层，不在前端重复实现数据库逻辑。

pub mod db;
pub mod gift;
pub mod images;
pub mod media;
pub mod models;
pub mod momo;

pub use db::{create_database, open_database, open_for_viewer, DbMode};
pub use images::{process_image, process_media, ProcessOptions, ProcessedImage};
pub use models::*;
