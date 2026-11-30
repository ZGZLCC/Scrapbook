//! 礼品模式：把阅读器和数据库合成一个可双击的 exe。
//!
//! 文件布局（PE 的 overlay，不影响 Windows 加载 exe）：
//!
//! ```text
//! [Viewer exe 原始字节][manifest JSON][256px PNG 图标][数据库字节]
//! [manifest_len u64][icon_len u64][db_len u64][16 字节 magic]
//! ```
//!
//! 阅读器启动时读文件末尾 40 字节，发现 magic 就把数据库解到缓存目录再打开；
//! 没有 magic 就按普通阅读器启动。整个过程不需要编译器，也不需要外部文件。

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const GIFT_FORMAT: u32 = 1;
pub const GIFT_MAGIC: &[u8; 16] = b"SCRAPBOOKGIFT01\0";
const TRAILER_LEN: u64 = 40;
const MAX_MANIFEST_LEN: u64 = 1024 * 1024;
const MAX_ICON_LEN: u64 = 8 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GiftManifest {
    pub format: u32,
    /// 数据库内容哈希，用来做缓存文件名
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub created_at: String,
}

#[derive(Debug, Clone)]
pub struct GiftInfo {
    pub manifest: GiftManifest,
    pub icon: Vec<u8>,
    pub database_offset: u64,
    pub database_len: u64,
}

/// 检查一个 exe 是否带礼品 payload；普通 exe 返回 None。
pub fn inspect_gift(path: &Path) -> Result<Option<GiftInfo>> {
    let mut file = File::open(path).with_context(|| format!("无法读取 {}", path.display()))?;
    let file_len = file.metadata()?.len();
    if file_len <= TRAILER_LEN {
        return Ok(None);
    }

    file.seek(SeekFrom::End(-(TRAILER_LEN as i64)))?;
    let mut trailer = [0u8; 40];
    file.read_exact(&mut trailer)?;
    if &trailer[24..40] != GIFT_MAGIC {
        return Ok(None);
    }

    let manifest_len = u64::from_le_bytes(trailer[0..8].try_into().unwrap());
    let icon_len = u64::from_le_bytes(trailer[8..16].try_into().unwrap());
    let database_len = u64::from_le_bytes(trailer[16..24].try_into().unwrap());

    if manifest_len == 0 || manifest_len > MAX_MANIFEST_LEN {
        bail!("礼品清单损坏");
    }
    if icon_len > MAX_ICON_LEN {
        bail!("礼品图标过大");
    }
    if database_len == 0 {
        bail!("礼品数据库为空");
    }

    let payload_len = manifest_len
        .checked_add(icon_len)
        .and_then(|value| value.checked_add(database_len))
        .context("礼品长度溢出")?;
    let payload_start = file_len
        .checked_sub(TRAILER_LEN)
        .and_then(|value| value.checked_sub(payload_len))
        .context("礼品长度与文件大小不一致")?;

    file.seek(SeekFrom::Start(payload_start))?;
    let mut manifest_bytes = vec![0u8; manifest_len as usize];
    file.read_exact(&mut manifest_bytes)?;
    let manifest: GiftManifest =
        serde_json::from_slice(&manifest_bytes).context("礼品清单不是合法 JSON")?;
    if manifest.format != GIFT_FORMAT {
        bail!("这个礼品需要更新版本的 Scrapbook 才能打开");
    }

    let mut icon = vec![0u8; icon_len as usize];
    file.read_exact(&mut icon)?;

    Ok(Some(GiftInfo {
        manifest,
        icon,
        database_offset: payload_start + manifest_len + icon_len,
        database_len,
    }))
}

/// 把数据库写入礼品 exe；会覆盖目标文件。
pub fn write_gift(
    destination: &Path,
    viewer_exe: &Path,
    manifest: &GiftManifest,
    icon: &[u8],
    database: &Path,
) -> Result<()> {
    if !viewer_exe.is_file() {
        bail!("找不到阅读器可执行文件：{}", viewer_exe.display());
    }
    if destination == viewer_exe {
        bail!("不能覆盖正在运行的阅读器");
    }
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
    }
    if destination.exists() {
        fs::remove_file(destination)
            .with_context(|| format!("无法覆盖 {}", destination.display()))?;
    }
    fs::copy(viewer_exe, destination).with_context(|| "复制阅读器失败")?;
    append_gift(destination, manifest, icon, database)
}

/// 在已经复制好的阅读器 exe 末尾追加礼品 payload。
/// 单独拆出来是为了让 Windows 端在追加前修改 PE 图标资源。
pub fn append_gift(
    destination: &Path,
    manifest: &GiftManifest,
    icon: &[u8],
    database: &Path,
) -> Result<()> {
    if !database.is_file() {
        bail!("找不到数据库：{}", database.display());
    }
    let manifest_bytes = serde_json::to_vec(manifest)?;
    let database_len = fs::metadata(database)?.len();

    let mut output = OpenOptions::new()
        .append(true)
        .open(destination)
        .with_context(|| "无法写入礼品 exe")?;
    output.write_all(&manifest_bytes)?;
    output.write_all(icon)?;
    let mut database_file = File::open(database)?;
    let copied = std::io::copy(&mut database_file, &mut output)?;
    if copied != database_len {
        bail!("写入数据库时长度不一致");
    }
    output.write_all(&(manifest_bytes.len() as u64).to_le_bytes())?;
    output.write_all(&(icon.len() as u64).to_le_bytes())?;
    output.write_all(&database_len.to_le_bytes())?;
    output.write_all(GIFT_MAGIC)?;
    output.sync_all()?;

    Ok(())
}

/// 把礼品 exe 里的数据库流式解到目标路径（先写 .part 再改名）。
pub fn copy_gift_database(gift_exe: &Path, info: &GiftInfo, destination: &Path) -> Result<()> {
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
    }
    let temp = destination.with_extension("part");
    {
        let mut source = File::open(gift_exe)
            .with_context(|| format!("无法读取礼品：{}", gift_exe.display()))?;
        source.seek(SeekFrom::Start(info.database_offset))?;
        let mut limited = source.take(info.database_len);
        let mut target = File::create(&temp)?;
        let copied = std::io::copy(&mut limited, &mut target)?;
        if copied != info.database_len {
            let _ = fs::remove_file(&temp);
            bail!("赠送数据库不完整");
        }
        target.sync_all()?;
    }
    if destination.exists() {
        fs::remove_file(destination)?;
    }
    fs::rename(&temp, destination)?;
    Ok(())
}

pub fn hash_file(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1024 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gift_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let viewer = dir.path().join("viewer.exe");
        fs::write(&viewer, b"MZ fake viewer").unwrap();
        let database = dir.path().join("book.scrapbook");
        fs::write(&database, b"fake sqlite database").unwrap();
        let icon = vec![0x89, b'P', b'N', b'G', 1, 2, 3];
        let manifest = GiftManifest {
            format: GIFT_FORMAT,
            id: "abc123".into(),
            title: "礼物".into(),
            subtitle: "一个 Scrapbook".into(),
            created_at: "2026-11-29T00:00:00Z".into(),
        };
        let output = dir.path().join("gift.exe");
        write_gift(&output, &viewer, &manifest, &icon, &database).unwrap();

        let info = inspect_gift(&output).unwrap().expect("gift payload");
        assert_eq!(info.manifest.title, "礼物");
        assert_eq!(info.icon, icon);
        assert_eq!(info.database_len, 20);

        let extracted = dir.path().join("extracted.scrapbook");
        copy_gift_database(&output, &info, &extracted).unwrap();
        assert_eq!(fs::read(&extracted).unwrap(), b"fake sqlite database");

        assert!(inspect_gift(&viewer).unwrap().is_none());
        assert_eq!(hash_file(&database).unwrap().len(), 64);
    }
}
