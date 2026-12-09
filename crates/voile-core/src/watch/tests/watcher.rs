use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use super::TempDir;
use crate::draft::write_atomically;
use crate::watch::{Depth, WatchError, Watcher, concerns};

const DELAY: Duration = Duration::from_millis(100);
const PATIENCE: Duration = Duration::from_secs(5);

fn start(dir: &Path, depth: Depth) -> (Watcher, Receiver<Vec<PathBuf>>) {
    let (sender, receiver) = mpsc::channel();
    let watcher = Watcher::with_delay(dir, depth, DELAY, move |paths| {
        let _ = sender.send(paths);
    })
    .unwrap();
    (watcher, receiver)
}

fn wait_for(receiver: &Receiver<Vec<PathBuf>>, file: &Path) -> bool {
    let until = Instant::now() + PATIENCE;
    while let Some(left) = until.checked_duration_since(Instant::now()) {
        match receiver.recv_timeout(left) {
            Ok(paths) if paths.iter().any(|path| concerns(path, file)) => return true,
            Ok(_) => {}
            Err(_) => return false,
        }
    }
    false
}

fn settle(receiver: &Receiver<Vec<PathBuf>>) {
    while receiver.recv_timeout(DELAY * 4).is_ok() {}
}

#[test]
fn writing_a_file_reports_its_path() {
    let dir = TempDir::new("write");
    let path = dir.write("a.md", b"old\n");
    let (_watcher, receiver) = start(dir.path(), Depth::Shallow);
    fs::write(&path, b"new\n").unwrap();
    assert!(wait_for(&receiver, &path));
}

#[test]
fn replacing_a_file_by_renaming_reports_the_target() {
    let dir = TempDir::new("rename");
    let path = dir.write("a.md", b"old\n");
    let (_watcher, receiver) = start(dir.path(), Depth::Shallow);
    write_atomically(&path, b"new\n").unwrap();
    assert!(wait_for(&receiver, &path));
}

#[test]
fn deleting_a_file_reports_its_path() {
    let dir = TempDir::new("delete");
    let path = dir.write("a.md", b"old\n");
    let (_watcher, receiver) = start(dir.path(), Depth::Shallow);
    fs::remove_file(&path).unwrap();
    assert!(wait_for(&receiver, &path));
}

#[test]
fn a_burst_of_writes_is_reported_together() {
    let dir = TempDir::new("burst");
    let path = dir.write("a.md", b"0\n");
    let (_watcher, receiver) = start(dir.path(), Depth::Shallow);
    for step in 1..=5 {
        fs::write(&path, format!("{step}\n")).unwrap();
    }
    let first = receiver.recv_timeout(PATIENCE).unwrap();
    assert_eq!(
        first.iter().filter(|known| concerns(known, &path)).count(),
        1
    );
    assert!(matches!(
        receiver.recv_timeout(DELAY * 4),
        Err(RecvTimeoutError::Timeout)
    ));
}

#[test]
fn shallow_watches_ignore_files_in_subfolders() {
    let dir = TempDir::new("shallow");
    fs::create_dir(dir.path().join("sub")).unwrap();
    let nested = dir.path().join("sub").join("b.md");
    let path = dir.write("a.md", b"old\n");
    let (_watcher, receiver) = start(dir.path(), Depth::Shallow);
    fs::write(&nested, b"nested\n").unwrap();
    fs::write(&path, b"new\n").unwrap();
    let mut seen = Vec::new();
    let until = Instant::now() + DELAY * 10;
    while let Some(left) = until.checked_duration_since(Instant::now()) {
        match receiver.recv_timeout(left) {
            Ok(paths) => seen.extend(paths),
            Err(_) => break,
        }
    }
    assert!(seen.iter().any(|known| concerns(known, &path)));
    assert!(!seen.iter().any(|known| known == &nested));
}

#[test]
fn recursive_watches_report_files_in_subfolders() {
    let dir = TempDir::new("recursive");
    fs::create_dir(dir.path().join("sub")).unwrap();
    let nested = dir.path().join("sub").join("b.md");
    fs::write(&nested, b"old\n").unwrap();
    let (_watcher, receiver) = start(dir.path(), Depth::Recursive);
    settle(&receiver);
    fs::write(&nested, b"new\n").unwrap();
    assert!(wait_for(&receiver, &nested));
}

#[test]
fn watching_a_missing_folder_is_an_error() {
    let dir = TempDir::new("missing");
    let result = Watcher::new(&dir.path().join("nope"), Depth::Shallow, |_| {});
    assert!(matches!(result, Err(WatchError::Watch { .. })));
}

#[test]
fn dropping_the_watcher_stops_reporting() {
    let dir = TempDir::new("drop");
    let path = dir.write("a.md", b"old\n");
    let (watcher, receiver) = start(dir.path(), Depth::Shallow);
    drop(watcher);
    fs::write(&path, b"new\n").unwrap();
    let until = Instant::now() + PATIENCE;
    loop {
        match receiver.recv_timeout(DELAY) {
            Err(RecvTimeoutError::Disconnected) => break,
            Ok(_) | Err(RecvTimeoutError::Timeout) => {
                assert!(Instant::now() < until, "背景執行緒應該結束");
            }
        }
    }
}
