use std::fs;
use std::io::{self, Write as _};

use super::TempDir;
use crate::draft::write::replace_with;
use crate::draft::write_atomically;

#[test]
fn writes_new_and_replaces_existing_files_byte_for_byte() {
    let dir = TempDir::new("write");
    let path = dir.path().join("新檔.md");
    write_atomically(&path, b"first\n").unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"first\n");
    let crlf = "\u{feff}# 標題\r\n\r\n內文\r\n".as_bytes();
    write_atomically(&path, crlf).unwrap();
    assert_eq!(fs::read(&path).unwrap(), crlf);
    assert_eq!(dir.file_names(), ["新檔.md"]);
}

#[test]
fn failure_while_writing_keeps_the_original_and_removes_the_temp_file() {
    let dir = TempDir::new("interrupted");
    let path = dir.write("doc.md", b"original\r\n");
    let result = replace_with(&path, |file| {
        file.write_all(b"half of the new")?;
        Err(io::Error::other("模擬當機"))
    });
    assert!(result.is_err());
    assert_eq!(fs::read(&path).unwrap(), b"original\r\n");
    assert_eq!(dir.file_names(), ["doc.md"]);
}

#[test]
fn failure_to_replace_keeps_the_original() {
    let dir = TempDir::new("blocked");
    let target = dir.path().join("folder.md");
    fs::create_dir(&target).unwrap();
    fs::write(target.join("inside.md"), b"keep").unwrap();
    assert!(write_atomically(&target, b"new").is_err());
    assert_eq!(fs::read(target.join("inside.md")).unwrap(), b"keep");
    assert_eq!(dir.file_names(), ["folder.md"]);
}

#[test]
fn missing_folder_is_an_error_not_a_panic() {
    let dir = TempDir::new("nofolder");
    let path = dir.path().join("沒有這個資料夾").join("a.md");
    assert!(write_atomically(&path, b"x").is_err());
}

#[cfg(windows)]
#[test]
fn read_only_files_are_not_replaced() {
    let dir = TempDir::new("readonly");
    let path = dir.write("doc.md", b"original\n");
    let mut permissions = fs::metadata(&path).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&path, permissions.clone()).unwrap();
    let result = write_atomically(&path, b"new\n");
    #[expect(
        clippy::permissions_set_readonly_false,
        reason = "測試結束要能刪除暫存資料夾"
    )]
    permissions.set_readonly(false);
    fs::set_permissions(&path, permissions).unwrap();
    assert!(result.is_err());
    assert_eq!(fs::read(&path).unwrap(), b"original\n");
    assert_eq!(dir.file_names(), ["doc.md"]);
}

#[test]
fn the_new_content_reaches_the_disk_before_it_replaces_the_original() {
    let source = include_str!("../write.rs");
    let synced = source.find("output.sync_all()?;");
    assert!(synced.is_some(), "寫入流程不可以拿掉 sync_all");
    let replaced = "write_temp(&temp, &target, fill).and_then(|()| fs::rename(&temp, &target))";
    assert!(source.contains(replaced), "必須先寫完暫存檔再改名");
}
