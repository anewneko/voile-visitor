use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use iced::futures::StreamExt;
use iced::futures::executor::block_on;
use voile_core::draft::ContentHash;

use super::harness::{Files, Harness, long_document};
use crate::browser::Message;
use crate::browser::tab::Content;
use crate::browser::watching::{Event, watch_folder};
use crate::conflict::{Choice, Prompt};

fn changed(harness: &mut Harness, path: &Path) {
    harness.send(Message::Watch(Event::Changed(vec![path.to_path_buf()])));
}

fn tab_content(harness: &Harness, index: usize) -> &Content {
    &harness.browser.tabs[index].content
}

#[test]
fn external_changes_reload_an_unmodified_page_and_keep_the_reading_position() {
    let files = Files::new();
    let original = long_document("甲", &["一", "二"]);
    let path = files.write("a.md", &original);
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.scroll_to(20);
    assert_eq!(harness.top_block().0, 20);
    let updated = format!("AI 加的第一段\n\n{original}");
    files.write("a.md", &updated);
    changed(&mut harness, &path);
    assert_eq!(harness.loaded().document.source(), updated);
    assert_eq!(harness.loaded().base, ContentHash::of(&updated));
    assert!(!harness.active().is_modified());
    assert!(harness.status().starts_with("檔案已被外部修改，已重新載入"));
    assert_eq!(harness.top_block().0, 21);
}

#[test]
fn background_tabs_reload_and_keep_their_position() {
    let files = Files::new();
    let original = long_document("甲", &["一", "二"]);
    let a = files.write("a.md", &original);
    let b = files.write("b.md", "# 乙\n");
    let mut harness = Harness::new(&[a.clone(), b]);
    harness.scroll_to(20);
    let b_id = harness.browser.tabs[1].id;
    harness.send(Message::TabPressed(b_id));
    harness.send(Message::DragEnded);
    let updated = format!("AI 加的第一段\n\n{original}");
    files.write("a.md", &updated);
    changed(&mut harness, &a);
    let Content::Page(loaded) = tab_content(&harness, 0) else {
        panic!("背景分頁仍是已載入的文件");
    };
    assert_eq!(loaded.document.source(), updated);
    let a_id = harness.browser.tabs[0].id;
    harness.send(Message::TabPressed(a_id));
    assert_eq!(harness.top_block().0, 21);
}

#[test]
fn external_changes_with_unsaved_edits_ask_instead_of_reloading() {
    let files = Files::new();
    let path = files.write("a.md", "# 標題\n\n段落\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.type_at_start(1, "我的");
    files.write("a.md", "AI 改的\n");
    changed(&mut harness, &path);
    assert_eq!(
        harness.prompt(),
        Some(Prompt::SaveConflict { closing: false })
    );
    assert_eq!(harness.loaded().document.source(), "# 標題\n\n我的段落\n");
    assert!(harness.status().contains("有未存的變更"));
    harness.choose(Choice::TakeFile);
    assert_eq!(harness.prompt(), None);
    assert_eq!(harness.loaded().document.source(), "AI 改的\n");
    assert!(!harness.active().is_modified());
    assert_eq!(harness.store().load(&path).unwrap(), None);
}

#[test]
fn keeping_mine_overwrites_the_file_and_the_resulting_event_is_ignored() {
    let files = Files::new();
    let path = files.write("a.md", "段落\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.type_at_start(0, "我的");
    files.write("a.md", "AI 改的\n");
    changed(&mut harness, &path);
    changed(&mut harness, &path);
    assert_eq!(
        harness.prompt(),
        Some(Prompt::SaveConflict { closing: false })
    );
    harness.choose(Choice::KeepMine);
    assert_eq!(fs::read_to_string(&path).unwrap(), "我的段落\n");
    changed(&mut harness, &path);
    assert_eq!(harness.prompt(), None);
    assert!(harness.status().starts_with("已儲存"));
}

#[test]
fn our_own_save_does_not_reload() {
    let files = Files::new();
    let path = files.write("a.md", "# 標題\n\n段落\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.type_at_start(1, "新");
    harness.send(Message::Save);
    assert_eq!(fs::read_to_string(&path).unwrap(), "# 標題\n\n新段落\n");
    assert!(harness.loaded().editor.editing().is_some());
    changed(&mut harness, &path);
    assert!(harness.loaded().editor.editing().is_some());
    assert!(harness.status().starts_with("已儲存"));
    assert_eq!(harness.prompt(), None);
}

#[test]
fn deleting_an_unmodified_file_shows_the_not_found_page_until_it_returns() {
    let files = Files::new();
    let path = files.write("a.md", "# 甲\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    fs::remove_file(&path).unwrap();
    changed(&mut harness, &path);
    assert!(harness.is_missing());
    changed(&mut harness, &path);
    assert!(harness.is_missing());
    files.write("a.md", "# 回來了\n");
    changed(&mut harness, &path);
    assert_eq!(harness.loaded().document.source(), "# 回來了\n");
}

#[test]
fn deleting_a_modified_file_keeps_the_edits_as_a_draft() {
    let files = Files::new();
    let path = files.write("a.md", "段落\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.type_at_start(0, "我的");
    fs::remove_file(&path).unwrap();
    changed(&mut harness, &path);
    assert!(harness.is_missing());
    assert!(harness.status().contains("保留為草稿"));
    let draft = harness.store().load(&path).unwrap().expect("草稿已保留");
    assert_eq!(draft.text, "我的段落\n");
    files.write("a.md", "段落\n");
    changed(&mut harness, &path);
    assert_eq!(harness.loaded().document.source(), "我的段落\n");
    assert!(harness.active().is_modified());
}

#[test]
fn unrelated_changes_are_ignored_and_folder_changes_recheck_open_files() {
    let files = Files::new();
    let path = files.write("a.md", "舊\n");
    let other = files.write("other.md", "別的\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    files.write("a.md", "新\n");
    changed(&mut harness, &other);
    changed(&mut harness, &files.path("sub/a.md"));
    assert_eq!(harness.loaded().document.source(), "舊\n");
    let folder = path.parent().expect("有上層資料夾").to_path_buf();
    changed(&mut harness, &folder);
    assert_eq!(harness.loaded().document.source(), "新\n");
}

#[test]
fn invalid_utf8_shows_the_failed_page() {
    let files = Files::new();
    let path = files.write("a.md", "舊\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    fs::write(&path, [b'a', 0xff]).unwrap();
    changed(&mut harness, &path);
    assert!(matches!(harness.active().content, Content::Failed(_)));
}

#[cfg(windows)]
#[test]
fn locked_files_are_read_again_once_released() {
    use std::io::Write as _;
    use std::os::windows::fs::OpenOptionsExt as _;

    let files = Files::new();
    let path = files.write("a.md", "舊\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    let mut locked = fs::OpenOptions::new()
        .write(true)
        .truncate(true)
        .share_mode(0)
        .open(&path)
        .unwrap();
    locked.write_all("寫入中\n".as_bytes()).unwrap();
    let release = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(400));
        drop(locked);
    });
    changed(&mut harness, &path);
    release.join().unwrap();
    assert_eq!(harness.loaded().document.source(), "寫入中\n");
}

#[test]
fn the_folder_watcher_reports_changed_files() {
    let files = Files::new();
    let path = files.write("a.md", "舊\n");
    let folder: PathBuf = path.parent().expect("有上層資料夾").to_path_buf();
    let mut stream = Box::pin(watch_folder(&folder));
    let (sender, receiver) = mpsc::channel();
    let watched = path.clone();
    std::thread::spawn(move || {
        while let Some(event) = block_on(stream.next()) {
            let Event::Changed(paths) = event else {
                continue;
            };
            if paths
                .iter()
                .any(|changed| voile_core::watch::concerns(changed, &watched))
            {
                let _ = sender.send(());
                return;
            }
        }
    });
    std::thread::sleep(Duration::from_millis(100));
    fs::write(&path, "新\n").unwrap();
    assert!(receiver.recv_timeout(Duration::from_secs(5)).is_ok());
}
