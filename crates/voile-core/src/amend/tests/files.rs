use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use crate::amend::{AmendError, create, new_path, read, replace_text, write};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let serial = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("voile-amend-{}-{serial}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn file(&self, contents: impl AsRef<[u8]>) -> PathBuf {
        let path = self.0.join("書.md");
        fs::write(&path, contents).unwrap();
        path
    }

    fn names(&self) -> Vec<String> {
        fs::read_dir(&self.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn set_modified(path: &Path, to: SystemTime) {
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(to).unwrap();
}

#[test]
fn writes_the_version_that_was_read() {
    let dir = TempDir::new();
    let path = dir.file("\u{feff}甲\r\n>!密!<\r\n乙");
    let read_once = read(&path).unwrap();
    let text = replace_text(&read_once.text, "乙", "丙").unwrap();
    let stamp = write(&path, &text, read_once.stamp).unwrap();
    assert_eq!(
        fs::read(&path).unwrap(),
        "\u{feff}甲\r\n>!密!<\r\n丙".as_bytes()
    );
    assert_eq!(read(&path).unwrap().stamp, stamp);
    assert_eq!(dir.names(), ["書.md"]);
}

#[test]
fn a_file_changed_after_reading_is_left_alone() {
    let dir = TempDir::new();
    let path = dir.file("甲\n");
    let stamp = read(&path).unwrap().stamp;
    fs::write(&path, "使用者的修改\n").unwrap();
    assert!(matches!(
        write(&path, "AI\n", stamp),
        Err(AmendError::Changed)
    ));
    assert_eq!(fs::read_to_string(&path).unwrap(), "使用者的修改\n");
    fs::remove_file(&path).unwrap();
    assert!(matches!(
        write(&path, "AI\n", stamp),
        Err(AmendError::Changed)
    ));
    assert_eq!(dir.names(), Vec::<String>::new());
}

#[test]
fn the_same_content_written_again_is_another_version() {
    let dir = TempDir::new();
    let path = dir.file(">!hunter2!<\n");
    let stamp = read(&path).unwrap().stamp;
    fs::write(&path, ">!hunter2!<\n").unwrap();
    set_modified(&path, SystemTime::now() + Duration::from_secs(2));
    assert_ne!(read(&path).unwrap().stamp, stamp);
    assert!(matches!(
        write(&path, "x\n", stamp),
        Err(AmendError::Changed)
    ));
}

#[test]
fn a_failed_write_keeps_the_original() {
    let dir = TempDir::new();
    let path = dir.file("甲\n");
    let stamp = read(&path).unwrap().stamp;
    let held = hold(&path);
    let result = write(&path, "乙\n", stamp);
    drop(held);
    assert!(
        matches!(result, Err(AmendError::Write { .. })),
        "{result:?}"
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), "甲\n");
    assert_eq!(dir.names(), ["書.md"]);
}

#[cfg(windows)]
fn hold(path: &Path) -> fs::File {
    use std::os::windows::fs::OpenOptionsExt as _;
    const SHARE_READ: u32 = 1;
    fs::File::options()
        .read(true)
        .share_mode(SHARE_READ)
        .open(path)
        .unwrap()
}

#[test]
fn text_in_another_encoding_is_not_read() {
    let dir = TempDir::new();
    let path = dir.file([0xb4, 0xfa, 0xb8, 0xd5]);
    assert!(matches!(read(&path), Err(AmendError::NotUtf8 { .. })));
}

#[test]
fn new_documents_never_replace_a_file() {
    let dir = TempDir::new();
    let path = new_path(&dir.0, "子/孫\\新.md").unwrap();
    let stamp = create(&path, "# 新\r\n\r\n>!密!<").unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "# 新\r\n\r\n>!密!<");
    assert_eq!(read(&path).unwrap().stamp, stamp);
    assert!(matches!(
        create(&path, "另一份"),
        Err(AmendError::Exists { .. })
    ));
    let folder = dir.0.join("資料夾.md");
    fs::create_dir(&folder).unwrap();
    assert!(matches!(
        create(&folder, "x"),
        Err(AmendError::Exists { .. })
    ));
    assert_eq!(fs::read_to_string(&path).unwrap(), "# 新\r\n\r\n>!密!<");
}

#[test]
fn only_names_the_library_holds_are_accepted() {
    let root = Path::new("root");
    for relative in [
        "",
        " ",
        "a",
        "a.txt",
        "../a.md",
        "x/../a.md",
        "x\\..\\a.md",
        "/a.md",
        "\\a.md",
        "x//a.md",
        "C:/a.md",
        "C:a.md",
        "a.md:s.md",
        ".a.md",
        ".git/a.md",
        "node_modules/a.md",
        "a.md.",
        "a.md ",
        "x /a.md",
        "CON.md",
        "nul/a.md",
        "a\n.md",
        "a?.md",
        "\\\\server\\a.md",
        "./a.md",
    ] {
        assert!(
            matches!(new_path(root, relative), Err(AmendError::BadPath { .. })),
            "{relative:?}"
        );
    }
    assert_eq!(
        new_path(root, "x/a.MARKDOWN").unwrap(),
        root.join("x").join("a.MARKDOWN")
    );
}

#[test]
fn new_documents_with_markers_that_do_not_work_are_refused() {
    let dir = TempDir::new();
    let path = dir.0.join("新.md");
    for content in ["# >!密!<\n", "密碼：>!密\n", "密碼：>!密!<\n---\n"] {
        assert!(matches!(
            create(&path, content),
            Err(AmendError::Exposed(1))
        ));
    }
    assert!(matches!(
        create(&path, "密碼：>!（已遮蔽）!<\n"),
        Err(AmendError::MaskedContent)
    ));
    assert_eq!(dir.names(), Vec::<String>::new());
}
