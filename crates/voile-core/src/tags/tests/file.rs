use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::super::file::write;
use super::super::{add_to_file, remove_from_file};
use super::{TagError, tags};
use crate::draft::{ContentHash, SaveError};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let serial = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("voile-tags-{name}-{}-{serial}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn write(&self, name: &str, contents: impl AsRef<[u8]>) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, contents).unwrap();
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn entries(dir: &Path) -> usize {
    fs::read_dir(dir).unwrap().count()
}

#[test]
fn writes_the_new_tags_into_the_file() {
    let dir = TempDir::new("write");
    let path = dir.write("書.md", "\u{feff}---\r\ntags: [a]\r\n---\r\n內文");
    let added = add_to_file(&path, &tags(&["b"])).unwrap();
    assert_eq!(added.changed, ["b"]);
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "\u{feff}---\r\ntags: [a, b]\r\n---\r\n內文"
    );
    let removed = remove_from_file(&path, &tags(&["a"])).unwrap();
    assert_eq!(removed.tags, ["b"]);
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "\u{feff}---\r\ntags: [b]\r\n---\r\n內文"
    );
    assert_eq!(entries(&dir.0), 1);
}

#[test]
fn leaves_the_file_alone_when_nothing_changes() {
    let dir = TempDir::new("same");
    let path = dir.write("書.md", "---\ntags: [a]\n---\n");
    let before = fs::metadata(&path).unwrap().modified().unwrap();
    let result = add_to_file(&path, &tags(&["a"])).unwrap();
    assert_eq!(result.text, None);
    assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), before);
}

#[test]
fn refuses_to_overwrite_a_file_changed_after_reading() {
    let dir = TempDir::new("conflict");
    let original = "---\ntags: [a]\n---\n";
    let path = dir.write("書.md", original);
    let retagged = super::super::add(original, &tags(&["b"])).unwrap();
    fs::write(&path, "AI 剛改過\n").unwrap();
    let error = write(&path, &retagged, ContentHash::of(original)).unwrap_err();
    assert!(
        matches!(error, TagError::Save(SaveError::Conflict { .. })),
        "{error:?}"
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), "AI 剛改過\n");
}

#[test]
fn reports_missing_and_non_utf8_files() {
    let dir = TempDir::new("bad");
    let missing = add_to_file(&dir.0.join("沒有.md"), &tags(&["a"])).unwrap_err();
    assert!(matches!(missing, TagError::Read { .. }), "{missing:?}");
    let binary = dir.write("壞.md", [0xff, 0xfe, 0x41]);
    let error = add_to_file(&binary, &tags(&["a"])).unwrap_err();
    assert!(matches!(error, TagError::NotUtf8 { .. }), "{error:?}");
    assert_eq!(fs::read(&binary).unwrap(), [0xff, 0xfe, 0x41]);
}

#[test]
fn leaves_the_file_alone_when_the_frontmatter_is_invalid() {
    let dir = TempDir::new("invalid");
    let text = "---\ntitle: [壞\n---\n";
    let path = dir.write("書.md", text);
    assert!(add_to_file(&path, &tags(&["a"])).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
}
