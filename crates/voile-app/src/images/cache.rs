use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use sha2::{Digest, Sha256};

pub(crate) const CACHE_LIMIT: u64 = 200 * 1024 * 1024;
pub(crate) const CACHE_DAYS: u64 = 7;
pub(crate) const FRESH_FOR: Duration = Duration::from_hours(CACHE_DAYS * 24);
const KEEP_AFTER_EVICTION: u64 = CACHE_LIMIT / 4 * 3;
const SUFFIX: &str = ".img";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DiskCache {
    dir: PathBuf,
}

pub(crate) struct Cached {
    pub bytes: Vec<u8>,
    pub fresh: bool,
}

impl DiskCache {
    pub(crate) fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub(crate) fn in_config_dir() -> Option<Self> {
        voile_core::draft::config_dir().map(|dir| Self::new(dir.join("image-cache")))
    }

    fn path(&self, url: &str) -> PathBuf {
        let digest = Sha256::digest(url.as_bytes());
        let name = digest.iter().fold(String::new(), |mut name, byte| {
            let _ = write!(name, "{byte:02x}");
            name
        });
        self.dir.join(format!("{name}{SUFFIX}"))
    }

    pub(crate) fn read(&self, url: &str) -> Option<Cached> {
        let path = self.path(url);
        let bytes = fs::read(&path).ok()?;
        let fresh = fs::metadata(&path)
            .and_then(|meta| meta.modified())
            .ok()
            .and_then(|modified| SystemTime::now().duration_since(modified).ok())
            .is_some_and(|age| age < FRESH_FOR);
        Some(Cached { bytes, fresh })
    }

    pub(crate) fn write(&self, url: &str, bytes: &[u8]) {
        if fs::create_dir_all(&self.dir).is_err() {
            return;
        }
        let path = self.path(url);
        let temporary = path.with_extension("tmp");
        let written = File::create(&temporary).and_then(|mut file| file.write_all(bytes));
        if written.is_err() || fs::rename(&temporary, &path).is_err() {
            let _ = fs::remove_file(&temporary);
            return;
        }
        evict(&self.dir, CACHE_LIMIT, KEEP_AFTER_EVICTION);
    }

    pub(crate) fn size(&self) -> u64 {
        cached_files(&self.dir).map(|(_, len, _)| len).sum()
    }

    pub(crate) fn clear(&self) -> u64 {
        for (_, _, path) in cached_files(&self.dir) {
            let _ = fs::remove_file(path);
        }
        self.size()
    }
}

fn cached_files(dir: &Path) -> impl Iterator<Item = (SystemTime, u64, PathBuf)> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(SUFFIX))
        .filter_map(|entry| {
            let meta = entry.metadata().ok()?;
            Some((meta.modified().ok()?, meta.len(), entry.path()))
        })
}

pub(crate) fn evict(dir: &Path, limit: u64, keep: u64) {
    let mut files: Vec<(SystemTime, u64, PathBuf)> = cached_files(dir).collect();
    let mut total: u64 = files.iter().map(|(_, len, _)| len).sum();
    if total <= limit {
        return;
    }
    files.sort_by_key(|(modified, _, _)| *modified);
    for (_, len, path) in files {
        if total <= keep {
            break;
        }
        if fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(len);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::{Duration, SystemTime};

    use super::{DiskCache, evict};

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("voile-image-cache-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn round_trips_bytes_by_url() {
        let dir = temp_dir("round");
        let cache = DiskCache::new(dir.clone());
        assert!(cache.read("https://a/x.png").is_none());
        cache.write("https://a/x.png", b"abc");
        let cached = cache.read("https://a/x.png").unwrap();
        assert_eq!(cached.bytes, b"abc");
        assert!(cached.fresh);
        assert!(cache.read("https://a/y.png").is_none());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn clearing_removes_cached_images_and_reports_what_is_left() {
        let dir = temp_dir("clear");
        let cache = DiskCache::new(dir.clone());
        assert_eq!(cache.size(), 0);
        cache.write("https://a/x.png", &[0; 7]);
        cache.write("https://a/y.png", &[0; 5]);
        fs::write(dir.join("unrelated.txt"), b"keep").unwrap();
        assert_eq!(cache.size(), 12);
        assert_eq!(cache.clear(), 0);
        assert!(cache.read("https://a/x.png").is_none());
        assert!(dir.join("unrelated.txt").exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn eviction_removes_oldest_files_first() {
        let dir = temp_dir("evict");
        let cache = DiskCache::new(dir.clone());
        for (index, url) in ["old", "mid", "new"].iter().enumerate() {
            cache.write(url, &[0; 10]);
            let path = cache.path(url);
            let file = fs::File::options().write(true).open(&path).unwrap();
            let age = Duration::from_secs(1000 * (3 - index as u64));
            file.set_modified(SystemTime::now() - age).unwrap();
        }
        evict(&dir, 25, 20);
        assert_eq!(cache.size(), 20);
        assert!(cache.read("old").is_none());
        assert!(cache.read("mid").is_some());
        assert!(cache.read("new").is_some());
        let _ = fs::remove_dir_all(dir);
    }
}
