mod cache;
mod decode;
mod fetch;
mod pool;

use std::io;
use std::path::{Path, PathBuf};

use iced::futures::channel::oneshot;
use voile_core::link::LinkTarget;

use crate::i18n::images::Failure;
use crate::render::Picture;
pub(crate) use cache::{CACHE_DAYS, CACHE_LIMIT, DiskCache};

const MAX_FILE: u64 = 50 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum ImageKey {
    Local(PathBuf),
    Remote(String),
}

impl ImageKey {
    pub(crate) fn local(&self) -> Option<&Path> {
        match self {
            Self::Local(path) => Some(path),
            Self::Remote(_) => None,
        }
    }
}

pub(crate) fn resolve(
    src: &str,
    base_dir: &Path,
    root: Option<&Path>,
) -> Result<ImageKey, Failure> {
    match LinkTarget::resolve_in(src, base_dir, root) {
        LinkTarget::File { path, .. } => Ok(ImageKey::Local(path)),
        LinkTarget::External(url) if is_web(&url) => Ok(ImageKey::Remote(url)),
        LinkTarget::SameDocument { .. } => Err(Failure::NoPlace),
        LinkTarget::External(_) | LinkTarget::Unsupported(_) => Err(Failure::UnsupportedAddress),
    }
}

fn is_web(url: &str) -> bool {
    let lower = url.get(..8).unwrap_or(url).to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fetch {
    CacheOnly,
    Network,
    Refresh,
}

pub(crate) fn load(key: &ImageKey, fetch: Fetch, cache: Option<&DiskCache>) -> Picture {
    let bytes = match (key, fetch) {
        (ImageKey::Local(path), _) => read_local(path),
        (ImageKey::Remote(url), Fetch::CacheOnly) => {
            match cache.and_then(|cache| cache.read(url)) {
                Some(cached) => Ok(cached.bytes),
                None => return Picture::Blocked,
            }
        }
        (ImageKey::Remote(url), Fetch::Network | Fetch::Refresh) => {
            fetch::remote(url, fetch == Fetch::Refresh, cache)
        }
    };
    match bytes {
        Ok(bytes) => decode::decode(&bytes),
        Err(reason) => Picture::Failed(reason),
    }
}

pub(crate) async fn load_in_background(
    key: ImageKey,
    fetch: Fetch,
    cache: Option<DiskCache>,
) -> Picture {
    let (sender, receiver) = oneshot::channel();
    pool::run(move || {
        let _ = sender.send(load(&key, fetch, cache.as_ref()));
    });
    receiver
        .await
        .unwrap_or_else(|_| Picture::Failed(Failure::Interrupted))
}

pub(crate) async fn cache_size(cache: DiskCache) -> u64 {
    in_background(move || cache.size()).await
}

pub(crate) async fn clear_cache(cache: DiskCache) -> u64 {
    in_background(move || cache.clear()).await
}

async fn in_background(work: impl FnOnce() -> u64 + Send + 'static) -> u64 {
    let (sender, receiver) = oneshot::channel();
    std::thread::spawn(move || {
        let _ = sender.send(work());
    });
    receiver.await.unwrap_or_default()
}

fn read_local(path: &Path) -> Result<Vec<u8>, Failure> {
    let meta = std::fs::metadata(path).map_err(|error| read_error(&error))?;
    if meta.is_dir() {
        return Err(Failure::Folder);
    }
    if meta.len() > MAX_FILE {
        return Err(Failure::LargeFile);
    }
    std::fs::read(path).map_err(|error| read_error(&error))
}

fn read_error(error: &io::Error) -> Failure {
    match error.kind() {
        io::ErrorKind::NotFound => Failure::NotFound,
        io::ErrorKind::PermissionDenied => Failure::NoPermission,
        _ => Failure::Unreadable {
            error: error.to_string(),
        },
    }
}

#[cfg(test)]
pub(crate) fn sample_png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    let image = image::RgbaImage::from_pixel(width, height, image::Rgba([1, 2, 3, 255]));
    image
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .expect("可編碼 PNG");
    bytes
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{DiskCache, Fetch, ImageKey, load, resolve};
    use crate::render::Picture;

    #[test]
    fn resolves_local_paths_like_links() {
        let base = Path::new("C:/books/notes");
        let root = Some(Path::new("C:/books"));
        let local = |src: &str| resolve(src, base, root).unwrap();
        assert_eq!(
            local("img/a%20b.png"),
            ImageKey::Local(PathBuf::from("C:/books/notes/img/a b.png"))
        );
        assert_eq!(
            local("<img/中 文.png>"),
            ImageKey::Local(PathBuf::from("C:/books/notes/img/中 文.png"))
        );
        assert_eq!(
            local("/assets/x.png"),
            ImageKey::Local(PathBuf::from("C:/books/assets/x.png"))
        );
        assert_eq!(
            local("file:///D:/pics/y.png"),
            ImageKey::Local(PathBuf::from("D:/pics/y.png"))
        );
    }

    #[test]
    fn web_images_are_remote_and_other_schemes_are_refused() {
        let base = Path::new("C:/books");
        assert_eq!(
            resolve("HTTPS://example.com/a.png", base, None),
            Ok(ImageKey::Remote("HTTPS://example.com/a.png".to_owned()))
        );
        assert!(resolve("mailto:a@b.c", base, None).is_err());
        assert!(resolve("data:image/png;base64,AAAA", base, None).is_err());
        assert!(resolve("", base, None).is_err());
    }

    #[test]
    fn missing_files_and_folders_fail_with_reasons() {
        let dir = std::env::temp_dir();
        let missing = ImageKey::Local(dir.join("voile-no-such-image.png"));
        assert!(matches!(
            load(&missing, Fetch::Network, None),
            Picture::Failed(reason) if reason == "找不到檔案"
        ));
        assert!(matches!(
            load(&ImageKey::Local(dir), Fetch::Network, None),
            Picture::Failed(reason) if reason.to_string().contains("資料夾")
        ));
    }

    #[test]
    fn cache_only_shows_cached_web_images_and_blocks_the_rest() {
        let dir = std::env::temp_dir().join(format!("voile-cache-only-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cache = DiskCache::new(dir.clone());
        let cached = ImageKey::Remote("https://example.invalid/cached.png".to_owned());
        let unseen = ImageKey::Remote("https://example.invalid/unseen.png".to_owned());
        cache.write(
            "https://example.invalid/cached.png",
            &super::sample_png(3, 2),
        );
        assert!(matches!(
            load(&cached, Fetch::CacheOnly, Some(&cache)),
            Picture::Ready { size, .. } if size == iced::Size::new(3.0, 2.0)
        ));
        assert_eq!(
            load(&unseen, Fetch::CacheOnly, Some(&cache)),
            Picture::Blocked
        );
        assert_eq!(load(&unseen, Fetch::CacheOnly, None), Picture::Blocked);
        let _ = std::fs::remove_dir_all(dir);
    }
}
