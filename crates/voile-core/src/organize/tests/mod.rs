mod merge;
mod moves;
mod originals;
mod split;
mod units;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::delete::{RecycleError, RecycleFault};
use crate::library::{Library, LibraryEntry, Registry};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

fn aside(path: &Path) -> Result<PathBuf, RecycleError> {
    let bin = path.with_extension("recycled");
    fs::rename(path, &bin)
        .map_err(|error| RecycleError::Failed(RecycleFault::System(error.to_string())))?;
    Ok(bin)
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let serial = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "voile-organize-{name}-{}-{serial}",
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

struct Fixture {
    _books: TempDir,
    _config: TempDir,
    registry: Registry,
    entry: LibraryEntry,
}

impl Fixture {
    fn new(name: &str) -> Self {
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

    fn path(&self, relative: &str) -> PathBuf {
        relative
            .split('/')
            .fold(self.entry.root().to_path_buf(), |path, part| {
                path.join(part)
            })
    }

    fn write(&self, relative: &str, contents: &str) -> PathBuf {
        let path = self.path(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, contents).unwrap();
        path
    }

    fn read(&self, relative: &str) -> String {
        fs::read_to_string(self.path(relative)).unwrap()
    }

    fn scan(&self) {
        let mut library =
            Library::open(&self.entry, &self.registry.index_file(&self.entry)).unwrap();
        library.scan(|_| {}).unwrap();
    }
}
