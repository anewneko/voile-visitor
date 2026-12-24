mod access;
mod index;
mod metadata;
mod outline;
mod paths;
mod perf;
mod registry;
mod scan;
mod tree;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::{Library, LibraryEntry, Registry};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let serial = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "voile-library-{name}-{}-{serial}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn write(&self, relative: &str, contents: &str) -> PathBuf {
        let path = self.0.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, contents).unwrap();
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Fixture {
    books: TempDir,
    config: TempDir,
    registry: Registry,
    entry: LibraryEntry,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let books = TempDir::new(&format!("{name}-books"));
        let config = TempDir::new(&format!("{name}-config"));
        let mut registry = Registry::load(config.path()).unwrap();
        let entry = registry.add(books.path()).unwrap();
        Self {
            books,
            config,
            registry,
            entry,
        }
    }

    fn open(&self) -> Library {
        Library::open(&self.entry, &self.registry.index_file(&self.entry)).unwrap()
    }

    fn scanned(&self) -> Library {
        let mut library = self.open();
        library.scan(|_| {}).unwrap();
        library
    }
}

fn relatives(library: &Library) -> Vec<String> {
    library
        .documents()
        .unwrap()
        .into_iter()
        .map(|document| document.relative)
        .collect()
}
