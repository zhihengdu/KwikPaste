//! 图片落盘：按内容哈希分片存储原图与缩略图。
//!
//! 目录布局（`content` 字段存文件名 `<hash>.png`，分片目录由此函数推导，不入库）：
//! ```text
//! <app_local_data>/resources/clipboard-images/
//!   origin/<hash[..2]>/<hash>.png       原图（PNG），复制时落盘
//!   thumbnails/<hash[..2]>/<hash>.png   缩略图（PNG，最长边 <= THUMBNAIL_MAX），首次预览时按需生成
//!   formats/<hash[..2]>/<hash>.formats   随图保存的源应用私有剪贴板格式（见 `formats` 模块），可能没有
//! ```
//! `formats` 只在本机粘回时用，不进备份，也不同步。
//! 文件名取「PNG 字节的 blake3」：同一张图重复复制 → 同字节 → 同文件名，落盘幂等，
//! 且与去重指纹同源（image 的 `content_hash` 即对 PNG 字节哈希）。
//! 按 hash 前 2 位 hex 分 256 个子目录，避免重度使用下单目录文件爆量。
//!
//! 缩略图的解码/缩放/编码不在复制热路径上——`store` 只写原图，缩略图由
//! [`ImageStore::ensure_thumbnail_async`] 在前端首次展示时按需生成并缓存，
//! 同时生成的张数受信号量限制，一屏图片首次出现时不会起几十个解码线程。

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use anyhow::Context;
use blake3::Hasher;
use clipboard_rs::common::{RustImage, RustImageData};
use tokio::sync::Semaphore;

use super::formats::{self, PrivateFormat};
use super::payload::ImagePayload;
use crate::error::{AppError, Result};
use crate::paths::CorePaths;

/// 缩略图最长边像素。仅用于列表预览，够清晰即可。
pub const THUMBNAIL_MAX: u32 = 300;

/// 剪贴板图片目录名，挂在 [`CorePaths::resources_dir`] 下（与 `app-icons` 并列）。
const IMAGES_DIR: &str = "clipboard-images";
const ORIGIN_DIR: &str = "origin";
const THUMBNAILS_DIR: &str = "thumbnails";
/// 单图文件记录的缩略图缓存目录名，挂在图片根目录下。
pub(crate) const FILE_THUMBNAILS_DIR: &str = "file-thumbnails";
/// 随图保存的私有剪贴板格式的目录名，挂在图片根目录下。
pub(crate) const FORMATS_DIR: &str = "formats";
/// 私有格式旁挂文件的扩展名。
pub(crate) const FORMATS_EXTENSION: &str = "formats";

/// 一次图片落盘的结果，交给 ingest 写入 `ClipboardItem`。
pub struct StoredImage {
    /// 入库 `content`：图片文件名 `<hash>.png`（不含分片目录）。
    pub file_name: String,
    /// 去重指纹来源：PNG 字节的 blake3（十六进制）。
    #[allow(dead_code)]
    pub content_digest: String,
    pub width: i64,
    pub height: i64,
    /// 原图字节数。
    pub size: i64,
}

/// 图片存储器：持有 app data 下的 `resources/clipboard-images` 根目录。
/// 由 `Core` 持有，监听线程与各项操作共用。
#[derive(Clone)]
pub struct ImageStore {
    images_root: Arc<RwLock<PathBuf>>,
    /// 同时生成缩略图的并发许可；解码 / 缩放大图是 CPU 密集活，多张同时跑只会互相拖慢。
    thumbnail_permits: Arc<Semaphore>,
}

impl ImageStore {
    /// 解析 `<data_root>/resources/clipboard-images` 作为根。
    pub fn new(paths: &CorePaths) -> Result<Self> {
        let images_root = paths.resources_dir()?.join(IMAGES_DIR);
        Ok(Self::with_root(images_root))
    }

    #[cfg(test)]
    pub(crate) fn for_test(images_root: PathBuf) -> Self {
        Self::with_root(images_root)
    }

    fn with_root(images_root: PathBuf) -> Self {
        Self {
            images_root: Arc::new(RwLock::new(images_root)),
            thumbnail_permits: Arc::new(Semaphore::new(thumbnail_parallelism())),
        }
    }

    /// 重新绑定到当前真实数据根；数据目录热迁移后由存储命令调用。
    pub fn rebase(&self, paths: &CorePaths) -> Result<()> {
        let next = paths.resources_dir()?.join(IMAGES_DIR);
        *self
            .images_root
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = next;
        Ok(())
    }

    /// 落盘原图，返回 [`StoredImage`]。已存在且大小一致的文件跳过写入（幂等）。
    ///
    /// 缩略图**不在此生成**——它已移出复制热路径，改由 [`Self::ensure_thumbnail`] 在
    /// 前端首次预览时按需生成并缓存。复制路径只做「哈希 + 写原图」，避免大图编解码卡顿。
    pub fn store(&self, image: &ImagePayload) -> Result<StoredImage> {
        let content_digest = blake3_hex(&image.bytes);
        let file_name = format!("{content_digest}.png");

        let origin_path = self.shard_path(ORIGIN_DIR, &content_digest, &file_name);
        write_if_absent(&origin_path, &image.bytes)?;

        Ok(StoredImage {
            file_name,
            content_digest,
            width: i64::from(image.width),
            height: i64::from(image.height),
            size: image.bytes.len() as i64,
        })
    }

    /// 确保缩略图存在并返回其绝对路径：已存在直接返回；否则读原图 → 解码 → 缩放 → 编码 PNG → 落盘。
    ///
    /// 供 `get_clipboard_image_path(thumbnail=true)` 调用。把生成放在「读」而非「写」侧，
    /// 既将解码/编码移出复制热路径，又因「返回前文件已确保存在」天然避免前端加载到半成品文件。
    pub fn ensure_thumbnail(&self, file_name: &str) -> Result<PathBuf> {
        let thumb_path = self.thumbnail_path(file_name);
        if thumb_path.exists() {
            return Ok(thumb_path);
        }

        let origin_path = self.origin_path(file_name);
        let thumb_bytes = encode_thumbnail(&origin_path)?;
        write_if_absent(&thumb_path, &thumb_bytes)?;
        Ok(thumb_path)
    }

    /// [`Self::ensure_thumbnail`] 的异步版本：先拿并发许可，再到阻塞线程池里解码，
    /// 已存在的缩略图不占许可直接返回。列表首次展示与预览取图都走这里。
    ///
    /// 必须在 core 的 tokio runtime 里调用；宿主经 `Core::ensure_thumbnail` 使用。
    pub(crate) async fn ensure_thumbnail_async(&self, file_name: &str) -> Result<PathBuf> {
        let thumb_path = self.thumbnail_path(file_name);
        if thumb_path.exists() {
            return Ok(thumb_path);
        }

        let _permit = self
            .thumbnail_permits
            .clone()
            .acquire_owned()
            .await
            .map_err(|err| AppError::Clipboard(format!("thumbnail semaphore closed: {err}")))?;
        let store = self.clone();
        let file_name = file_name.to_owned();
        let work = tokio::task::spawn_blocking(move || {
            // 外层读取 future 取消后也要等正在运行的解码真正结束才交回许可。
            let _permit = _permit;
            store.ensure_thumbnail(&file_name)
        });
        let _cancel = crate::runtime::CancelOnDrop(work.abort_handle());
        work.await
            .map_err(|err| AppError::Clipboard(format!("thumbnail task join failed: {err}")))?
    }

    /// 存下这张图随附的私有格式：没有就删掉旧的，旁挂文件总是对应最近一次复制。
    pub fn store_formats(&self, file_name: &str, formats: &[PrivateFormat]) -> Result<()> {
        let path = self.formats_path(file_name);
        if formats.is_empty() {
            remove_if_present(&path)?;
            remove_dir_if_empty(path.parent());
            return Ok(());
        }
        write_atomic(&path, &formats::encode(formats))
    }

    /// 读这张图随附的私有格式；没有或读不出来时返回空，照样能按图粘贴。
    pub fn load_formats(&self, file_name: &str) -> Vec<PrivateFormat> {
        let path = self.formats_path(file_name);
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
            Err(err) => {
                log::warn!("read clipboard formats {path:?} failed: {err}");
                return Vec::new();
            }
        };
        formats::decode(&bytes).unwrap_or_else(|| {
            log::warn!("clipboard formats {path:?} are unreadable");
            Vec::new()
        })
    }

    /// 删除一张图片的原图、缩略图和私有格式。缩略图懒生成、可能不存在，缺失文件视作成功（幂等）。
    /// 删后顺手清理变空的分片目录（`origin/<ab>`、`thumbnails/<ab>`、`formats/<ab>`）。
    ///
    /// 调用前提：库里该图至多一行（image 去重指纹源自 PNG 字节，落盘文件名即字节哈希），
    /// 故删行后该文件必为孤儿，可直接删，无需引用计数。其余 IO 错误上抛由调用方记日志。
    pub fn remove(&self, file_name: &str) -> Result<()> {
        let paths = [
            self.origin_path(file_name),
            self.thumbnail_path(file_name),
            self.formats_path(file_name),
        ];
        for path in &paths {
            remove_if_present(path)?;
        }
        // 分片目录可能被同前缀的其他图共享，非空时保留——remove_dir 只删空目录，
        // 非空 / 不存在都返回 Err，一并忽略；目录清理是尽力而为，不影响删图结果。
        for path in &paths {
            remove_dir_if_empty(path.parent());
        }
        Ok(())
    }

    /// 一张图片在磁盘上的占用：原图 + 已生成的缩略图 + 私有格式；读不到的文件按 0 计。
    pub fn stored_bytes(&self, file_name: &str) -> u64 {
        [
            self.origin_path(file_name),
            self.thumbnail_path(file_name),
            self.formats_path(file_name),
        ]
        .iter()
        .filter_map(|path| std::fs::metadata(path).ok())
        .map(|metadata| metadata.len())
        .sum()
    }

    /// 由文件名解析原图绝对路径（分片目录从文件名前 2 位推导）。供写回/粘贴使用。
    pub fn origin_path(&self, file_name: &str) -> PathBuf {
        self.shard_path(ORIGIN_DIR, shard_key(file_name), file_name)
    }

    /// 由文件名解析缩略图绝对路径。供前端预览取图。
    pub fn thumbnail_path(&self, file_name: &str) -> PathBuf {
        self.shard_path(THUMBNAILS_DIR, shard_key(file_name), file_name)
    }

    /// 由文件名解析私有格式旁挂文件的绝对路径：`<hash>.png` → `formats/<ab>/<hash>.formats`。
    pub fn formats_path(&self, file_name: &str) -> PathBuf {
        self.shard_path(FORMATS_DIR, shard_key(file_name), file_name)
            .with_extension(FORMATS_EXTENSION)
    }

    /// 拼图片路径。文件名多半来自记录的 `content`（可能是同步或导入来的任意字符串）：
    /// 不合法的名字一律换成 [`INVALID_IMAGE_NAME`]，路径始终落在图片目录里、且指向不存在的文件，
    /// 读取报错、删除无事发生，不会被 `join` 换成别处的绝对路径。
    fn shard_path(&self, kind_dir: &str, shard_src: &str, file_name: &str) -> PathBuf {
        let (shard_src, file_name) = if is_valid_image_file_name(file_name) {
            (shard_src, file_name)
        } else {
            ("00", INVALID_IMAGE_NAME)
        };
        self.images_root()
            .join(kind_dir)
            .join(shard_dir(shard_src))
            .join(file_name)
    }

    fn images_root(&self) -> PathBuf {
        self.images_root
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }
}

/// 不合法的图片文件名拼路径时的替身：带 `-`，永远不是合法名字，也不会被 [`ImageStore::store`] 写出来。
const INVALID_IMAGE_NAME: &str = "invalid-image-name.png";

/// 图片文件名是否合法：`<ASCII 字母数字>.png`（落盘的名字是内容哈希的 hex）。
fn is_valid_image_file_name(file_name: &str) -> bool {
    file_name.strip_suffix(".png").is_some_and(|stem| {
        !stem.is_empty() && stem.bytes().all(|byte| byte.is_ascii_alphanumeric())
    })
}

/// 校验图片文件名：必须是单层 `<ASCII 字母数字>.png`。文件名来自记录的 `content`，可能是同步或导入来的
/// 任意字符串，拼路径前先过这一关（[`ImageStore`] 拼路径时也会兜底），防止路径穿越。
pub fn validate_image_file_name(file_name: &str) -> Result<()> {
    if !is_valid_image_file_name(file_name) {
        return Err(AppError::Clipboard(format!(
            "invalid image file name: {file_name:?}"
        )));
    }
    Ok(())
}

/// 磁盘缩略图串行生成，避免多个窗口同时解码大原图或重复写入同一个文件。
fn thumbnail_parallelism() -> usize {
    1
}

/// 分片子目录名：取来源串前 2 个字节（hash 恒为 hex，必有 2 位）；
/// 异常的短串、前 2 个字节不是完整字符时兜底为 `00`，保证始终有一层分片。
fn shard_dir(src: &str) -> &str {
    src.get(..2).unwrap_or("00")
}

/// 从文件名 `<hash>.png` 取分片来源（即 hash 本身）。
fn shard_key(file_name: &str) -> &str {
    file_name.split('.').next().unwrap_or(file_name)
}

fn blake3_hex(bytes: &[u8]) -> String {
    let mut hasher = Hasher::new();
    hasher.update(bytes);
    hasher.finalize().to_hex().to_string()
}

/// 写完同目录临时文件再原子替换；大小一致时复用，旧的残缺文件在重新采集时修复。
fn write_if_absent(path: &Path, bytes: &[u8]) -> Result<()> {
    if path
        .metadata()
        .is_ok_and(|meta| meta.len() == bytes.len() as u64)
    {
        return Ok(());
    }
    write_atomic(path, bytes)
}

/// 写到同目录临时文件再原子替换，读的一方不会看到写了一半的文件。
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("failed to create image dir {parent:?}"))?;
    }
    let mut temp = tempfile::NamedTempFile::new_in(path.parent().unwrap_or_else(|| Path::new(".")))
        .with_context(|| format!("failed to create temporary image for {path:?}"))?;
    temp.write_all(bytes)
        .with_context(|| format!("failed to write image {path:?}"))?;
    temp.persist(path)
        .map_err(|err| err.error)
        .with_context(|| format!("failed to publish image {path:?}"))?;
    Ok(())
}

/// 删文件；文件不存在时静默成功（幂等），其余 IO 错误上抛。
fn remove_if_present(path: &Path) -> Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(AppError::from(
            anyhow::Error::new(err).context(format!("failed to remove image {path:?}")),
        )),
    }
}

/// 尽力删除空目录：`remove_dir` 仅在目录为空时成功，非空（仍有同分片的其他图）/
/// 不存在都返回 `Err`，一律忽略——目录清理不影响删图结果，无需上抛。
fn remove_dir_if_empty(dir: Option<&Path>) {
    if let Some(dir) = dir {
        let _ = std::fs::remove_dir(dir);
    }
}

/// 把原图 PNG 字节解码 → 生成缩略图（最长边 <= [`THUMBNAIL_MAX`]，保持比例）→ 重新编码 PNG。
/// 原图可能来自同步或备份导入，解码按 [`crate::imaging`] 的上限。编码交给 clipboard-rs：
/// 泛型在它那里单态化，享受它的 opt-level 3（见根 Cargo.toml）。
fn encode_thumbnail(path: &Path) -> Result<Vec<u8>> {
    #[cfg(target_os = "macos")]
    if let Some(thumb) = crate::imaging::image_io::disk_thumbnail(path, THUMBNAIL_MAX)? {
        let mut encoded = std::io::Cursor::new(Vec::new());
        thumb
            .write_to(&mut encoded, image::ImageFormat::Png)
            .map_err(clip_err)?;
        return Ok(encoded.into_inner());
    }
    let image = crate::imaging::open(path)
        .and_then(image::ImageReader::decode)
        .map_err(clip_err)?;
    let thumb = RustImageData::from_dynamic_image(image.thumbnail(THUMBNAIL_MAX, THUMBNAIL_MAX));
    Ok(thumb.to_png().map_err(clip_err)?.get_bytes().to_vec())
}

fn clip_err<E: std::fmt::Display>(err: E) -> AppError {
    AppError::Clipboard(err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 用 image crate 生成一张纯色 PNG 作测试输入。
    fn sample_png(w: u32, h: u32) -> Vec<u8> {
        use std::io::Cursor;
        let buf = image::RgbaImage::from_pixel(w, h, image::Rgba([10, 20, 30, 255]));
        let mut out = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(buf)
            .write_to(&mut out, image::ImageFormat::Png)
            .unwrap();
        out.into_inner()
    }

    fn temp_store() -> (tempdir_guard::TempDir, ImageStore) {
        let dir = tempdir_guard::TempDir::new();
        let store = ImageStore::for_test(dir.path().join("resources").join("clipboard-images"));
        (dir, store)
    }

    #[test]
    fn stores_origin_under_hash_shard_without_thumbnail() {
        let (_dir, store) = temp_store();
        let payload = ImagePayload {
            bytes: sample_png(64, 48),
            width: 64,
            height: 48,
        };

        let stored = store.store(&payload).unwrap();
        assert!(stored.file_name.ends_with(".png"));
        assert_eq!(stored.file_name, format!("{}.png", stored.content_digest));
        assert_eq!(stored.width, 64);
        assert_eq!(stored.height, 48);
        assert!(stored.size > 0);

        // 原图落在 <前2位>/<file_name>；缩略图此刻尚未生成（移出热路径）。
        let origin = store.origin_path(&stored.file_name);
        let thumb = store.thumbnail_path(&stored.file_name);
        assert!(origin.exists(), "origin should exist: {origin:?}");
        assert!(
            !thumb.exists(),
            "thumbnail should NOT exist before ensure_thumbnail: {thumb:?}"
        );
        assert_eq!(
            origin.parent().unwrap().file_name().unwrap().to_str(),
            Some(&stored.content_digest[..2])
        );
        // 原图字节与输入一致（未改动）。
        assert_eq!(std::fs::read(&origin).unwrap(), payload.bytes);
    }

    #[test]
    fn ensure_thumbnail_generates_then_caches() {
        let (_dir, store) = temp_store();
        let payload = ImagePayload {
            bytes: sample_png(64, 48),
            width: 64,
            height: 48,
        };
        let stored = store.store(&payload).unwrap();

        // 首次：从原图生成缩略图并返回其路径。
        let thumb = store.ensure_thumbnail(&stored.file_name).unwrap();
        assert!(thumb.exists(), "thumbnail should be generated: {thumb:?}");
        assert_eq!(thumb, store.thumbnail_path(&stored.file_name));
        let first_bytes = std::fs::read(&thumb).unwrap();
        assert!(!first_bytes.is_empty());

        // 再次：命中缓存，路径一致、内容不变（幂等，不重复编码）。
        let thumb2 = store.ensure_thumbnail(&stored.file_name).unwrap();
        assert_eq!(thumb, thumb2);
        assert_eq!(std::fs::read(&thumb2).unwrap(), first_bytes);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn ensure_thumbnail_async_generates_then_caches_like_sync() {
        let (_dir, store) = temp_store();
        let payload = ImagePayload {
            bytes: sample_png(64, 48),
            width: 64,
            height: 48,
        };
        let stored = store.store(&payload).unwrap();

        let thumb = store
            .ensure_thumbnail_async(&stored.file_name)
            .await
            .unwrap();
        assert!(thumb.exists(), "thumbnail should be generated: {thumb:?}");
        assert_eq!(thumb, store.thumbnail_path(&stored.file_name));
        let first_bytes = std::fs::read(&thumb).unwrap();

        let again = store
            .ensure_thumbnail_async(&stored.file_name)
            .await
            .unwrap();
        assert_eq!(thumb, again);
        assert_eq!(std::fs::read(&again).unwrap(), first_bytes);
    }

    #[test]
    fn accepts_plain_png_file_name() {
        assert!(validate_image_file_name("abcdef0123.png").is_ok());
    }

    #[test]
    fn rejects_traversal_and_subpaths() {
        for bad in [
            "",
            "evil.txt",
            "../secret.png",
            "..\\secret.png",
            "sub/dir.png",
            "a/b.png",
            "/abs.png",
            "name..png", // 含 ".." 序列，保守拒绝
            ".png",
            "中.png",
            "a中.png",
            "C:\\Users\\x\\doc.png",
            "C:doc.png",
        ] {
            assert!(
                validate_image_file_name(bad).is_err(),
                "should reject: {bad:?}"
            );
        }
    }

    #[test]
    fn paths_of_invalid_names_stay_inside_the_image_dir() {
        let (dir, store) = temp_store();
        for bad in [
            "中.png",
            "a中.png",
            "C:\\Users\\x\\doc.docx",
            "/etc/passwd",
            "",
        ] {
            for path in [store.origin_path(bad), store.thumbnail_path(bad)] {
                assert!(path.starts_with(dir.path()), "{bad:?} -> {path:?}");
                assert!(path.ends_with(INVALID_IMAGE_NAME), "{bad:?} -> {path:?}");
            }
            assert_eq!(store.stored_bytes(bad), 0);
            assert!(store.remove(bad).is_ok());
        }
    }

    #[test]
    fn thumbnail_parallelism_stays_within_bounds() {
        assert!((1..=4).contains(&thumbnail_parallelism()));
    }

    #[test]
    fn ensure_thumbnail_errors_when_origin_missing() {
        let (_dir, store) = temp_store();
        // 原图从未落盘：ensure_thumbnail 读不到原图，报错而非 panic。
        let result = store.ensure_thumbnail("0000000000000000.png");
        assert!(result.is_err());
    }

    #[test]
    fn store_is_idempotent_for_same_bytes() {
        let (_dir, store) = temp_store();
        let payload = ImagePayload {
            bytes: sample_png(32, 32),
            width: 32,
            height: 32,
        };

        let a = store.store(&payload).unwrap();
        let b = store.store(&payload).unwrap();
        // 同字节 → 同文件名 / 同 digest，幂等。
        assert_eq!(a.file_name, b.file_name);
        assert_eq!(a.content_digest, b.content_digest);
    }

    #[test]
    fn recapture_repairs_truncated_origin() {
        let (_dir, store) = temp_store();
        let payload = ImagePayload {
            bytes: sample_png(32, 32),
            width: 32,
            height: 32,
        };
        let stored = store.store(&payload).unwrap();
        let origin = store.origin_path(&stored.file_name);

        for partial in [b"".as_slice(), &payload.bytes[..payload.bytes.len() / 2]] {
            std::fs::write(&origin, partial).unwrap();
            store.store(&payload).unwrap();
            assert_eq!(std::fs::read(&origin).unwrap(), payload.bytes);
        }
    }

    #[test]
    fn failed_publish_removes_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("image.png");
        std::fs::create_dir(&target).unwrap();

        assert!(write_if_absent(&target, b"image bytes").is_err());
        assert!(target.is_dir());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn remove_deletes_origin_and_thumbnail_idempotently() {
        let (_dir, store) = temp_store();
        let payload = ImagePayload {
            bytes: sample_png(40, 30),
            width: 40,
            height: 30,
        };
        let stored = store.store(&payload).unwrap();
        store.ensure_thumbnail(&stored.file_name).unwrap();

        let origin = store.origin_path(&stored.file_name);
        let thumb = store.thumbnail_path(&stored.file_name);
        assert!(origin.exists() && thumb.exists());

        store.remove(&stored.file_name).unwrap();
        assert!(!origin.exists(), "origin should be removed");
        assert!(!thumb.exists(), "thumbnail should be removed");
        // 分片目录已空 → 一并清理。
        assert!(
            !origin.parent().unwrap().exists(),
            "empty origin shard dir should be removed"
        );
        assert!(
            !thumb.parent().unwrap().exists(),
            "empty thumbnail shard dir should be removed"
        );

        // 再次删除：文件已不存在，仍成功（幂等）。
        store.remove(&stored.file_name).unwrap();
    }

    #[test]
    fn remove_keeps_shard_dir_when_other_image_shares_prefix() {
        let (_dir, store) = temp_store();
        let payload = ImagePayload {
            bytes: sample_png(40, 30),
            width: 40,
            height: 30,
        };
        let stored = store.store(&payload).unwrap();
        let shard = store
            .origin_path(&stored.file_name)
            .parent()
            .unwrap()
            .to_path_buf();

        // 模拟同前缀的另一张图占用同一分片目录。
        let sibling = shard.join("sibling.png");
        std::fs::write(&sibling, b"x").unwrap();

        store.remove(&stored.file_name).unwrap();
        // 目标图已删，但分片目录非空 → 必须保留，sibling 不受影响。
        assert!(!store.origin_path(&stored.file_name).exists());
        assert!(shard.exists(), "non-empty shard dir must be kept");
        assert!(sibling.exists(), "sibling image must survive");
    }

    #[test]
    fn remove_succeeds_when_thumbnail_never_generated() {
        let (_dir, store) = temp_store();
        let payload = ImagePayload {
            bytes: sample_png(16, 16),
            width: 16,
            height: 16,
        };
        let stored = store.store(&payload).unwrap();
        // 只落了原图，缩略图从未生成；remove 不应因缩略图缺失而失败。
        assert!(!store.thumbnail_path(&stored.file_name).exists());
        store.remove(&stored.file_name).unwrap();
        assert!(!store.origin_path(&stored.file_name).exists());
    }

    #[test]
    fn path_resolution_matches_store_layout() {
        let (_dir, store) = temp_store();
        let file_name = "abcdef0123456789.png";
        assert_eq!(
            store.origin_path(file_name),
            store
                .images_root()
                .join("origin")
                .join("ab")
                .join(file_name)
        );
        assert_eq!(
            store.thumbnail_path(file_name),
            store
                .images_root()
                .join("thumbnails")
                .join("ab")
                .join(file_name)
        );
    }

    /// 手动性能基线用的合成数据：向一个真实 KwikPaste 数据库写入 N 条大尺寸图片记录并落盘原图，
    /// 不生成缩略图，用来复现「首次展示时缩略图尚不存在」的冷路径。只在显式 `--ignored` 时运行。
    ///
    /// 环境变量：`KWIKPASTE_SEED_DB`（sqlite 文件）、`KWIKPASTE_SEED_IMAGES_ROOT`
    /// （`resources/clipboard-images` 目录）、`KWIKPASTE_SEED_COUNT`（默认 24）、
    /// `KWIKPASTE_SEED_WIDTH` / `KWIKPASTE_SEED_HEIGHT`（默认 2560 x 1600）。
    #[tokio::test]
    #[ignore = "writes synthetic rows into a real KwikPaste database; run with --ignored for manual profiling"]
    async fn seed_synthetic_images_for_manual_profiling() {
        use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

        use crate::clipboard::ingest::build_item;
        use crate::clipboard::payload::{ClipboardPayload, ImagePayload};
        use crate::db::items::insert_item;

        let db_path = std::env::var("KWIKPASTE_SEED_DB").expect("KWIKPASTE_SEED_DB is required");
        let images_root = std::env::var("KWIKPASTE_SEED_IMAGES_ROOT")
            .expect("KWIKPASTE_SEED_IMAGES_ROOT is required");
        let count = env_or("KWIKPASTE_SEED_COUNT", 24u32);
        let width = env_or("KWIKPASTE_SEED_WIDTH", 2560u32);
        let height = env_or("KWIKPASTE_SEED_HEIGHT", 1600u32);

        let options = SqliteConnectOptions::new()
            .filename(&db_path)
            .create_if_missing(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .expect("open seed database");
        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .expect("run migrations on seed database");

        let store = ImageStore::for_test(PathBuf::from(images_root));
        for seed in 0..count {
            let bytes = synthetic_png(width, height, seed);
            let payload = ClipboardPayload::Image(ImagePayload {
                bytes,
                width,
                height,
            });
            let item = build_item(&store, &payload)
                .expect("build synthetic image item")
                .expect("image capture is enabled by default");
            insert_item(&pool, &item)
                .await
                .expect("insert synthetic image row");
            assert!(store.origin_path(&item.content).exists());
            assert!(!store.thumbnail_path(&item.content).exists());
        }

        println!("seeded {count} synthetic {width}x{height} images into {db_path}");
    }

    fn env_or<T: std::str::FromStr>(key: &str, default: T) -> T {
        std::env::var(key)
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(default)
    }

    /// 渐变底 + 按 seed 变化的色块：每张字节不同（哈希不同），PNG 体积可控，解码尺寸真实。
    fn synthetic_png(w: u32, h: u32, seed: u32) -> Vec<u8> {
        use std::io::Cursor;

        let block_x = (seed * 97) % w.max(1);
        let block_y = (seed * 53) % h.max(1);
        let block = w / 6;
        let tint = ((seed * 41) % 200) as u8;
        let buf = image::RgbaImage::from_fn(w, h, |x, y| {
            let in_block =
                x >= block_x && x < block_x + block && y >= block_y && y < block_y + block;
            if in_block {
                image::Rgba([255 - tint, tint, 128, 255])
            } else {
                image::Rgba([
                    (x * 255 / w.max(1)) as u8,
                    (y * 255 / h.max(1)) as u8,
                    tint,
                    255,
                ])
            }
        });
        let mut out = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(buf)
            .write_to(&mut out, image::ImageFormat::Png)
            .unwrap();
        out.into_inner()
    }

    /// 极简自清理临时目录（避免引第三方 tempfile 依赖）。
    mod tempdir_guard {
        use std::path::{Path, PathBuf};

        pub struct TempDir(PathBuf);

        impl TempDir {
            pub fn new() -> Self {
                let path = std::env::temp_dir()
                    .join(format!("kwikpaste-imgstore-{}", uuid::Uuid::new_v4()));
                std::fs::create_dir_all(&path).unwrap();
                Self(path)
            }
            pub fn path(&self) -> &Path {
                &self.0
            }
        }

        impl Drop for TempDir {
            fn drop(&mut self) {
                std::fs::remove_dir_all(&self.0).ok();
            }
        }
    }
}
