use std::fs;
use std::path::Path;
use std::thread;
use std::time::Duration;

use iced::futures::StreamExt;
use iced_test::futures::futures::executor::block_on;
use iced_test::runtime::Action;
use iced_test::runtime::task::into_stream;
use voile_core::delete::RecycleError;
use voile_core::draft::{ContentHash, Draft};
use voile_core::watch::{Depth, Watcher};

use super::harness::{Files, Harness};
use super::tree_menu::{pick, right_click, shows};
use super::tree_rename::{library, rename};
use crate::browser::Message;
use crate::browser::delete::{DeleteForm, DeleteMessage};
use crate::browser::dialog::Dialog;
use crate::browser::rename::RenameMessage;
use crate::browser::sidebar::chosen::TreeItem;

fn delete(message: DeleteMessage) -> Message {
    Message::Delete(message)
}

fn form(harness: &Harness) -> &DeleteForm {
    match &harness.browser.dialog {
        Some(Dialog::Delete(form)) => form,
        other => panic!("應該開了刪除的彈窗：{other:?}"),
    }
}

fn ask(harness: &mut Harness, item: TreeItem) {
    harness.send(delete(DeleteMessage::Ask(item)));
}

fn document(path: &Path) -> TreeItem {
    TreeItem::Document(path.to_path_buf())
}

#[test]
fn deleting_asks_first_and_cancelling_changes_nothing() {
    let (files, mut harness) = library(&[]);
    right_click(&mut harness, "a.md");
    pick(&mut harness, "刪除…");
    for line in [
        "要刪除文件「a.md」嗎？",
        "1 份文件連到它，刪除後會變成斷鏈。",
        "會移到資源回收筒，需要時可以從那裡還原。",
    ] {
        assert!(shows(&harness.browser, line), "{line}");
    }
    pick(&mut harness, "取消");
    assert_eq!(harness.browser.dialog, None);
    assert!(files.path("books/a.md").exists());
}

#[test]
fn a_deleted_document_shows_missing_and_comes_back_when_restored() {
    let (files, mut harness) = library(&["books/a.md"]);
    let a = files.path("books/a.md");
    ask(&mut harness, document(&a));
    pick(&mut harness, "移到資源回收筒");
    assert_eq!(harness.browser.dialog, None);
    assert!(!a.exists());
    assert!(harness.is_missing());
    assert!(harness.status().starts_with("已移到資源回收筒"));
    let registry = harness.browser.libraries.registry().unwrap();
    let tree = voile_core::library::document_tree(registry, &registry.entries()[0]).unwrap();
    assert_eq!(tree.document_count(), 4);
    assert_eq!(
        fs::read_to_string(files.path("books/b.md")).unwrap(),
        "[甲](a.md) [丙](notes/c.md)\r\n\r\n尾"
    );
    fs::rename(files.path("books/a.md.recycled"), &a).unwrap();
    let changed = crate::browser::watching::Event::Changed(vec![a]);
    harness.send(Message::Watch(changed));
    assert!(!harness.is_missing());
}

#[test]
fn nothing_is_deleted_when_the_recycle_bin_cannot_take_it() {
    let (files, mut harness) = library(&["books/a.md"]);
    harness.browser.recycle = |_| Err(RecycleError::Unsupported);
    let a = files.path("books/a.md");
    ask(&mut harness, document(&a));
    pick(&mut harness, "移到資源回收筒");
    let problem = form(&harness).problem.as_ref().unwrap().to_string();
    assert!(problem.contains("沒有資源回收筒"), "{problem}");
    assert!(a.exists());
    assert!(!harness.is_missing());
}

#[test]
fn unsaved_changes_and_drafts_refuse_before_and_after_asking() {
    let (files, mut harness) = library(&["books/notes/sub/d.md"]);
    let d = files.path("books/notes/sub/d.md");
    let folder = TreeItem::Folder(files.path("books/notes"));
    ask(&mut harness, folder.clone());
    let base = ContentHash::of(fs::read(&d).unwrap());
    let draft = Draft::new(d.clone(), base, "草稿".to_owned());
    harness.store().save(&draft).unwrap();
    harness.send(delete(DeleteMessage::Confirm));
    let problem = form(&harness).problem.as_ref().unwrap().to_string();
    assert!(problem.contains("d.md 有未存的草稿"), "{problem}");
    harness.send(Message::Escape);
    harness.store().remove(&d).unwrap();
    harness.type_at_start(0, "新");
    for item in [document(&d), folder] {
        ask(&mut harness, item);
        assert_eq!(harness.browser.dialog, None);
        assert_eq!(
            harness.status(),
            "「d.md」有未存的變更，請先儲存或捨棄後再刪除"
        );
    }
    assert!(d.exists());
}

#[test]
fn a_folder_lists_its_contents_and_links_from_outside() {
    let (files, mut harness) = library(&[]);
    files.write("books/notes/.hidden/x.md", "x");
    right_click(&mut harness, "notes");
    pick(&mut harness, "刪除…");
    for line in [
        "要刪除資料夾「notes」嗎？",
        "裡面有 2 份文件、2 個其他檔案。",
        "資料夾外有 1 份文件連到裡面，刪除後會變成斷鏈。",
    ] {
        assert!(shows(&harness.browser, line), "{line}");
    }
    assert!(files.path("books/notes").exists());
}

fn finish_while_watched(files: &Files, harness: &mut Harness, message: Message) {
    let inner = files.path("books/notes/sub");
    let watched = |harness: &Harness| {
        let folders = harness
            .browser
            .tabs
            .iter()
            .map(crate::browser::tab::Tab::base_dir);
        folders
            .filter(|folder| !harness.browser.is_resting(folder))
            .any(|folder| folder == inner)
    };
    assert!(watched(harness));
    let alive = Watcher::new(&inner, Depth::Shallow, |_| {}).unwrap();
    let task = harness.browser.update(message);
    assert!(!watched(harness), "執行期間要先停止監看");
    let closing = thread::spawn(move || {
        thread::sleep(Duration::from_millis(200));
        drop(alive);
    });
    let mut stream = into_stream(task).unwrap();
    while let Some(action) = block_on(stream.next()) {
        if let Action::Output(message) = action {
            harness.send(message);
        }
    }
    closing.join().unwrap();
    assert_eq!(harness.browser.resting, None);
}

#[test]
fn a_folder_with_a_watched_document_can_be_renamed_and_deleted() {
    let (files, mut harness) = library(&["books/notes/sub/d.md"]);
    let folder = files.path("books/notes");
    harness.send(rename(RenameMessage::Ask(TreeItem::Folder(folder.clone()))));
    harness.send(rename(RenameMessage::Name("papers".to_owned())));
    harness.send(rename(RenameMessage::Submit));
    finish_while_watched(&files, &mut harness, rename(RenameMessage::Confirm));
    assert!(!folder.exists(), "{}", harness.status());
    let moved = files.path("books/papers/sub/d.md");
    assert_eq!(harness.active_path(), moved);
    assert!(!harness.is_missing());

    let (files, mut harness) = library(&["books/notes/sub/d.md"]);
    let folder = files.path("books/notes");
    ask(&mut harness, TreeItem::Folder(folder.clone()));
    finish_while_watched(&files, &mut harness, delete(DeleteMessage::Confirm));
    assert!(!folder.exists(), "{}", harness.status());
    assert!(harness.is_missing());
}
