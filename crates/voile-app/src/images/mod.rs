mod cache;
mod decode;
mod fetch;
mod pool;

use std::io;
use std::path::{Path, PathBuf};

use iced::futures::channel::oneshot;
use voile_core::link::LinkTarget;

use crate::render::Picture;
use cache::DiskCache;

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

pub(crate) fn resolve(src: &str, base_dir: &Path, root: Option<&Path>) -> Result<ImageKey, String> {
    match LinkTarget::resolve_in(src, base_dir, root) {
        LinkTarget::File { path, .. } => Ok(ImageKey::Local(path)),
        LinkTarget::External(url) if is_web(&url) => Ok(ImageKey::Remote(url)),
        LinkTarget::SameDocument { .. } => Err("沒有指定圖片位置".to_owned()),
        LinkTarget::External(_) | LinkTarget::Unsupported(_) => Err("不支援的網址".to_owned()),
    }
}

fn is_web(url: &str) -> bool {
    let lower = url.get(..8).unwrap_or(url).to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

pub(crate) fn load(key: &ImageKey, refresh: bool) -> Picture {
    let bytes = match key {
        ImageKey::Local(path) => read_local(path),
        ImageKey::Remote(url) => fetch::remote(url, refresh, DiskCache::in_config_dir().as_ref()),
    };
    match bytes {
        Ok(bytes) => decode::decode(&bytes),
        Err(reason) => Picture::Failed(reason),
    }
}

pub(crate) async fn load_in_background(key: ImageKey, refresh: bool) -> Picture {
    let (sender, receiver) = oneshot::channel();
    pool::run(move || {
        let _ = sender.send(load(&key, refresh));
    });
    receiver
        .await
        .unwrap_or_else(|_| Picture::Failed("載入中斷".to_owned()))
}

fn read_local(path: &Path) -> Result<Vec<u8>, String> {
    let meta = std::fs::metadata(path).map_err(|error| read_error(&error))?;
    if meta.is_dir() {
        return Err("這是資料夾，不是圖片".to_owned());
    }
    if meta.len() > MAX_FILE {
        return Err("檔案太大（超過 50 MB）".to_owned());
    }
    std::fs::read(path).map_err(|error| read_error(&error))
}

fn read_error(error: &io::Error) -> String {
    match error.kind() {
        io::ErrorKind::NotFound => "找不到檔案".to_owned(),
        io::ErrorKind::PermissionDenied => "沒有權限讀取".to_owned(),
        _ => format!("無法讀取：{error}"),
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{ImageKey, load, resolve};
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
        assert_eq!(
            load(&missing, false),
            Picture::Failed("找不到檔案".to_owned())
        );
        assert!(matches!(
            load(&ImageKey::Local(dir), false),
            Picture::Failed(reason) if reason.contains("資料夾")
        ));
    }
}
