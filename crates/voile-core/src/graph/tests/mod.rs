mod compose;
mod extract;
mod folder;
mod moves;
mod query;
mod relocate;
mod repair;
mod repair_files;
mod rewrite;

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::library::{Library, LibraryEntry, Registry};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

fn root() -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(r"C:\lib")
    } else {
        PathBuf::from("/lib")
    }
}

fn at(relative: &str) -> PathBuf {
    relative
        .split('/')
        .fold(root(), |path, part| path.join(part))
}

struct TempDir(PathBuf);

impl TempDir {
    pub(crate) fn new(name: &str) -> Self {
        let serial = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "voile-graph-{name}-{}-{serial}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(crate) struct Fixture {
    _books: TempDir,
    _config: TempDir,
    pub(crate) registry: Registry,
    pub(crate) entry: LibraryEntry,
}

impl Fixture {
    pub(crate) fn new(name: &str) -> Self {
        let books = TempDir::new(&format!("{name}-books"));
        let config = TempDir::new(&format!("{name}-config"));
        let mut registry = Registry::load(&config.0).unwrap();
        let entry = registry.add(&books.0).unwrap();
        Self {
            _books: books,
            _config: config,
            registry,
            entry,
        }
    }

    pub(crate) fn path(&self, relative: &str) -> PathBuf {
        relative
            .split('/')
            .fold(self.entry.root().to_path_buf(), |path, part| {
                path.join(part)
            })
    }

    pub(crate) fn write(&self, relative: &str, contents: &str) -> PathBuf {
        let path = self.path(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, contents).unwrap();
        path
    }

    pub(crate) fn read(&self, relative: &str) -> String {
        fs::read_to_string(self.path(relative)).unwrap()
    }

    pub(crate) fn scan(&self) {
        let mut library =
            Library::open(&self.entry, &self.registry.index_file(&self.entry)).unwrap();
        library.scan(|_| {}).unwrap();
    }
}
