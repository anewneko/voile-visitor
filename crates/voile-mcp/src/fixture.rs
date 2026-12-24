use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use voile_core::library::{Access, LibraryEntry, LibraryId, Registry};

use crate::options::Options;

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let serial = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("voile-mcp-{name}-{}-{serial}", std::process::id()));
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
    dirs: Vec<TempDir>,
    options: Options,
    books: PathBuf,
}

impl Fixture {
    pub(crate) fn empty(name: &str) -> Self {
        let base = TempDir::new(name);
        let config = base.0.join("config");
        let books = base.0.join("books");
        fs::create_dir_all(&config).unwrap();
        fs::create_dir_all(&books).unwrap();
        Self {
            dirs: vec![base],
            options: Options {
                config,
                read_only: false,
            },
            books,
        }
    }

    pub(crate) fn new(name: &str) -> Self {
        let fixture = Self::empty(name);
        Registry::load(fixture.config())
            .unwrap()
            .add(&fixture.books)
            .unwrap();
        fixture
    }

    pub(crate) fn config(&self) -> &Path {
        &self.options.config
    }

    pub(crate) fn options(&self) -> &Options {
        &self.options
    }

    pub(crate) fn read_only(&self) -> Options {
        Options {
            read_only: true,
            ..self.options.clone()
        }
    }

    pub(crate) fn restrict(&self, id: &LibraryId, access: Access) {
        let mut registry = Registry::load(self.config()).unwrap();
        registry.set_access(id, access).unwrap().unwrap();
    }

    pub(crate) fn books(&self) -> &Path {
        &self.books
    }

    pub(crate) fn write(&self, relative: &str, contents: &str) -> PathBuf {
        write_under(&self.books, relative, contents)
    }

    pub(crate) fn add_library(&mut self, name: &str, folder: &str) -> LibraryEntry {
        let base = TempDir::new(name);
        let root = base.0.join(folder);
        fs::create_dir_all(&root).unwrap();
        self.dirs.push(base);
        Registry::load(self.config()).unwrap().add(&root).unwrap()
    }
}

pub(crate) fn write_under(root: &Path, relative: &str, contents: &str) -> PathBuf {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, contents).unwrap();
    path
}
