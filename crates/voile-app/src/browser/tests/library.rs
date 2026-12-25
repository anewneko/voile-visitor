use std::sync::mpsc;
use std::time::Duration;
use std::{fs, io};

use iced_test::futures::futures::StreamExt;
use iced_test::futures::futures::executor::block_on;
use voile_core::library::{LibraryId, Registry};

use super::harness::{Files, Harness};
use crate::browser::Message;
use crate::browser::library::{Job, Libraries, LibraryMessage, Status, watch_library};

const WAIT: Duration = Duration::from_secs(10);
const QUIET: Duration = Duration::from_millis(1500);

fn with_registry(files: &Files) -> Harness {
    let mut harness = Harness::new(&[]);
    let registry = Registry::load(&files.path("config")).unwrap();
    harness.browser.libraries = Libraries::new(registry);
    harness
}

fn library(message: LibraryMessage) -> Message {
    Message::Library(message)
}

fn only_id(harness: &Harness) -> LibraryId {
    let entries = harness.browser.libraries.entries();
    assert_eq!(entries.len(), 1);
    entries[0].id().clone()
}

#[test]
fn choosing_a_folder_registers_a_library() {
    let files = Files::new();
    files.write("books/a.md", "# 甲\n");
    let mut harness = with_registry(&files);
    harness.send(library(LibraryMessage::Chosen(Some(files.path("books")))));
    let id = only_id(&harness);
    assert_eq!(harness.browser.libraries.status(&id), &Status::Opening);
    assert!(harness.status().starts_with("已新增書庫「books」"));
    let reloaded = Registry::load(&files.path("config")).unwrap();
    assert_eq!(reloaded.entries().len(), 1);
    harness.send(library(LibraryMessage::Chosen(None)));
    assert_eq!(harness.browser.libraries.entries().len(), 1);
}

#[test]
fn overlapping_folders_are_refused_with_the_reason() {
    let files = Files::new();
    files.write("books/inner/a.md", "# 甲\n");
    let mut harness = with_registry(&files);
    harness.send(library(LibraryMessage::Chosen(Some(
        files.path("books/inner"),
    ))));
    harness.send(library(LibraryMessage::Chosen(Some(files.path("books")))));
    assert_eq!(harness.browser.libraries.entries().len(), 1);
    let problem = harness.browser.libraries.problem().unwrap().to_string();
    assert!(problem.contains("已新增的書庫「inner」"), "{problem}");
    assert!(harness.status().starts_with("無法新增書庫"));
}

#[test]
fn removing_forgets_the_library_and_later_discards_its_index() {
    let files = Files::new();
    files.write("books/a.md", "# 甲\n");
    let mut harness = with_registry(&files);
    harness.send(library(LibraryMessage::Chosen(Some(files.path("books")))));
    let id = only_id(&harness);
    let registry = Registry::load(&files.path("config")).unwrap();
    let entry = registry.entries()[0].clone();
    let index = registry.index_file(&entry);
    fs::create_dir_all(index.parent().unwrap()).unwrap();
    fs::write(&index, b"").unwrap();
    harness.send(library(LibraryMessage::Remove(id)));
    assert_eq!(harness.browser.libraries.entries(), []);
    assert!(harness.status().contains("資料夾內的檔案不受影響"));
    assert!(!index.exists());
    assert!(files.path("books/a.md").exists());
}

#[test]
fn rescanning_restarts_the_worker_with_a_rebuild() {
    let files = Files::new();
    files.write("books/a.md", "# 甲\n");
    let mut harness = with_registry(&files);
    harness.send(library(LibraryMessage::Chosen(Some(files.path("books")))));
    let id = only_id(&harness);
    harness.send(library(LibraryMessage::Worker(
        id.clone(),
        Status::Ready {
            count: 1,
            archived: 0,
            rebuilt: false,
        },
    )));
    let before = harness.browser.libraries.jobs();
    harness.send(library(LibraryMessage::Rescan(id.clone())));
    let after = harness.browser.libraries.jobs();
    assert_ne!(before, after);
    assert!(after[0].rebuild);
    assert_eq!(harness.browser.libraries.status(&id), &Status::Opening);
}

#[test]
fn worker_reports_are_kept_and_problems_reach_the_status_bar() {
    let files = Files::new();
    files.write("books/a.md", "# 甲\n");
    let mut harness = with_registry(&files);
    harness.send(library(LibraryMessage::Chosen(Some(files.path("books")))));
    let id = only_id(&harness);
    let ready = Status::Ready {
        count: 3,
        archived: 0,
        rebuilt: true,
    };
    harness.send(library(LibraryMessage::Worker(id.clone(), ready.clone())));
    assert_eq!(harness.browser.libraries.status(&id), &ready);
    assert!(harness.status().contains("索引已損毀，已重新建立"));
    harness.send(library(LibraryMessage::Worker(
        LibraryId::clone(&id),
        Status::Failed(io::Error::other("磁碟已滿").into()),
    )));
    assert!(harness.status().contains("磁碟已滿"));
}

fn ready_counts(files: &Files) -> mpsc::Receiver<usize> {
    let mut registry = Registry::load(&files.path("config")).unwrap();
    let entry = registry.add(&files.path("books")).unwrap();
    let job = Job {
        index_file: registry.index_file(&entry),
        entry,
        generation: 0,
        rebuild: false,
    };
    let mut stream = Box::pin(watch_library(&job));
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        while let Some((_, status)) = block_on(stream.next()) {
            if let Status::Ready { count, .. } = status
                && sender.send(count).is_err()
            {
                return;
            }
        }
    });
    receiver
}

#[test]
fn the_worker_scans_then_follows_external_changes() {
    let files = Files::new();
    files.write("books/a.md", "# 甲\n");
    files.write("books/sub/b.md", "# 乙\n");
    let receiver = ready_counts(&files);
    assert_eq!(receiver.recv_timeout(WAIT), Ok(2));
    files.write("books/sub/c.md", "# 丙\n");
    assert_eq!(wait_for(&receiver, 3), Ok(3));
    fs::rename(files.path("books/sub"), files.path("books/moved")).unwrap();
    assert_eq!(wait_for(&receiver, 3), Ok(3));
    fs::remove_dir_all(files.path("books/moved")).unwrap();
    assert_eq!(wait_for(&receiver, 1), Ok(1));
}

#[test]
fn the_worker_stays_quiet_when_changes_leave_the_index_alone() {
    let files = Files::new();
    files.write("books/a.md", "# 甲\n");
    let receiver = ready_counts(&files);
    assert_eq!(receiver.recv_timeout(WAIT), Ok(1));
    files.write("books/.git/index.lock", "鎖\n");
    files.write("books/notes.txt", "不是 Markdown\n");
    std::thread::sleep(QUIET);
    files.write("books/b.md", "# 乙\n");
    assert_eq!(receiver.recv_timeout(WAIT), Ok(2));
}

fn wait_for(receiver: &mpsc::Receiver<usize>, expected: usize) -> Result<usize, String> {
    let mut last = None;
    while let Ok(count) = receiver.recv_timeout(WAIT) {
        last = Some(count);
        if count == expected {
            return Ok(count);
        }
    }
    Err(format!("等不到 {expected} 份，最後是 {last:?}"))
}

#[test]
fn rooted_links_open_from_the_library_root() {
    let files = Files::new();
    let start = files.write("books/sub/start.md", "# 起點\n");
    let target = files.write("books/b.md", "# 乙\n");
    let mut registry = Registry::load(&files.path("config")).unwrap();
    registry.add(&files.path("books")).unwrap();
    let mut harness = Harness::new(&[start]);
    harness.browser.libraries = Libraries::new(registry);
    harness.send(Message::Page(crate::render::Message::LinkClicked(
        "/b.md".to_owned(),
    )));
    assert_eq!(harness.active_path(), target);
}
