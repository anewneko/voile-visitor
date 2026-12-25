use std::path::PathBuf;
use std::sync::Arc;
use std::{fs, io};

use voile_core::delete::{Contents, DeletePlan};
use voile_core::draft::{ContentHash, Draft};
use voile_core::language::Reason;

use super::harness::{Files, Harness};
use super::language_library::{denied, shelf};
use super::language_window::{
    assert_status_translated, assert_view_translated, assert_window_translated,
};
use crate::browser::Message;
use crate::browser::create::{CreateMessage, NewKind};
use crate::browser::delete::{DeleteForm, DeleteMessage, delete_view};
use crate::browser::dialog::Dialog;
use crate::browser::mode::Mode;
use crate::browser::rename::{RenameForm, RenameMessage, Stage, rename_view};
use crate::browser::sidebar::chosen::TreeItem;

#[test]
fn creating_files_and_folders_changes_language() {
    let files = Files::new();
    let mut harness = shelf(&files, &[]);
    let ask = |kind| Message::Create(CreateMessage::Ask(kind, files.path("books")));
    for (kind, title, note) in [
        (
            NewKind::Document,
            "新增檔案",
            "沒有輸入 .md 或 .markdown 時，會自動加上 .md。",
        ),
        (
            NewKind::Folder,
            "新增資料夾",
            "只建立資料夾，不會開啟任何文件。",
        ),
    ] {
        harness.send(ask(kind));
        assert_window_translated(&harness, &[title, note, "位置", "建立", "取消"]);
        harness.send(Message::Create(CreateMessage::Submit));
        assert_window_translated(&harness, &["請輸入名稱"]);
        harness.send(Message::CloseDialog);
    }
    let chosen = |name: &str| Message::Create(CreateMessage::Chosen(Some(files.path(name))));
    harness.send(chosen("books/a.md"));
    assert_status_translated(&harness, "沒有新增檔案：");
    harness.send(chosen("books/new.md"));
    assert_status_translated(&harness, "已新增：");
    let begin = Message::Create(CreateMessage::Begin(files.path("books/none.md")));
    harness.send(begin.clone());
    assert_status_translated(&harness, "已新增：");
    assert!(harness.status().contains("，但沒有開啟：已新增"));
    harness.browser.status = None;
    harness.send(begin);
    assert!(harness.status().ends_with("，但沒有開啟"));
    assert_status_translated(&harness, "已新增：");
    harness.send(Message::SetMode(Mode::Locked));
    harness.browser.status = None;
    harness.send(Message::Create(CreateMessage::Begin(
        files.path("books/new.md"),
    )));
    assert!(harness.status().contains("這個分頁已鎖定編輯"));
    assert_status_translated(&harness, "已新增：");
}

#[test]
fn renaming_changes_language_at_every_step() {
    let files = Files::new();
    let mut harness = shelf(&files, &["books/b.md"]);
    let send = |harness: &mut Harness, message| harness.send(Message::Rename(message));
    let form = |harness: &Harness| match &harness.browser.dialog {
        Some(Dialog::Rename(form)) => RenameForm::clone(form),
        other => panic!("應該開了重新命名的彈窗：{other:?}"),
    };
    let folder = TreeItem::Folder(files.path("books/sub"));
    send(&mut harness, RenameMessage::Ask(folder));
    assert_window_translated(
        &harness,
        &[
            "重新命名資料夾",
            "裡面的檔案跟著資料夾走，指到裡面的連結與圖片會一起更新。",
        ],
    );
    harness.send(Message::CloseDialog);
    let document = TreeItem::Document(files.path("books/a.md"));
    send(&mut harness, RenameMessage::Ask(document.clone()));
    assert_window_translated(&harness, &["重新命名文件", "重新命名", "取消", "位置"]);
    send(&mut harness, RenameMessage::Submit);
    assert_window_translated(&harness, &["和目前的名稱相同，沒有改名"]);
    fs::write(files.path("books/bad.md"), [0xff, 0xfe, 0x00]).unwrap();
    send(&mut harness, RenameMessage::Name("z".to_owned()));
    send(&mut harness, RenameMessage::Submit);
    assert_window_translated(
        &harness,
        &["會更新 1 份文件中的 1 個連結。", "重新命名並更新連結"],
    );
    let asked = form(&harness);
    for (stage, line) in [
        (Stage::Planning(PathBuf::new()), "正在找出要更新的連結…"),
        (Stage::Running, "正在改名…"),
    ] {
        let form = RenameForm {
            stage,
            ..asked.clone()
        };
        assert_view_translated(line, || rename_view(&form));
    }
    harness.type_at_start(0, "mine ");
    send(&mut harness, RenameMessage::Confirm);
    assert!(form(&harness).problem.is_some());
    assert_window_translated(
        &harness,
        &["「b.md」有未存的變更，請先儲存或捨棄後再改名／移動"],
    );
    harness.send(Message::CloseDialog);
    let edited = TreeItem::Document(files.path("books/b.md"));
    send(&mut harness, RenameMessage::Ask(edited));
    assert_status_translated(&harness, "「b.md」有未存的變更，請先儲存或捨棄後再重新命名");
}

#[test]
fn deleting_changes_language_at_every_step() {
    let files = Files::new();
    let mut harness = shelf(&files, &["books/a.md"]);
    let send = |harness: &mut Harness, message| harness.send(Message::Delete(message));
    let document = TreeItem::Document(files.path("books/a.md"));
    send(&mut harness, DeleteMessage::Ask(document.clone()));
    assert_window_translated(
        &harness,
        &[
            "刪除文件",
            "要刪除文件「a.md」嗎？",
            "1 份文件連到它，刪除後會變成斷鏈。",
            "會移到資源回收筒，需要時可以從那裡還原。",
        ],
    );
    harness.send(Message::CloseDialog);
    let folder = TreeItem::Folder(files.path("books/sub"));
    let plan = |documents, others, incomplete, referrers| DeletePlan {
        path: files.path("books/sub"),
        contents: Some(Contents {
            documents,
            others,
            incomplete,
        }),
        referrers,
    };
    let unknown = || Err(Reason::new(io::Error::other("denied")));
    let forms = [
        (None, None, false, "正在查詢內容與連到它的文件…"),
        (None, Some(denied()), false, "denied"),
        (
            Some(plan(0, 0, false, Ok(2))),
            None,
            true,
            "資料夾外有 2 份文件連到裡面，刪除後會變成斷鏈。",
        ),
        (Some(plan(0, 0, false, Ok(0))), None, true, "裡面沒有檔案。"),
        (Some(plan(1, 0, false, Ok(0))), None, true, "正在刪除…"),
        (
            Some(plan(1, 0, false, Ok(0))),
            None,
            false,
            "裡面有 1 份文件。",
        ),
        (
            Some(plan(1, 2, false, unknown())),
            None,
            false,
            "無法查詢有哪些文件連到它：denied",
        ),
        (
            Some(plan(0, 0, true, Ok(0))),
            None,
            false,
            "裡面沒有檔案。有些資料夾讀不到，實際可能更多。",
        ),
        (
            Some(plan(3, 0, true, Ok(0))),
            None,
            false,
            "裡面有 3 份文件。有些資料夾讀不到，實際可能更多。",
        ),
        (
            Some(plan(3, 4, true, Ok(0))),
            None,
            false,
            "裡面有 3 份文件、4 個其他檔案。有些資料夾讀不到，實際可能更多。",
        ),
    ];
    for (plan, problem, running, line) in forms {
        let form = DeleteForm {
            item: folder.clone(),
            plan,
            problem,
            running,
        };
        assert_view_translated(line, || delete_view(&form));
    }
    let done = |result| DeleteMessage::Done(folder.clone(), Arc::new(result));
    send(&mut harness, done(Ok(None)));
    assert_status_translated(&harness, "已移到資源回收筒：");
    send(&mut harness, done(Ok(unknown().err())));
    assert!(
        harness
            .status()
            .ends_with("；書庫索引稍後才會更新（denied）")
    );
    assert_status_translated(&harness, "已移到資源回收筒：");
    send(&mut harness, done(Err(denied())));
    assert_status_translated(&harness, "沒有刪除：denied");
    let path = files.path("books/a.md");
    let text = fs::read_to_string(&path).unwrap();
    let draft = Draft {
        path,
        base: ContentHash::of(&text),
        saved_at: 0,
        text,
    };
    harness.store().save(&draft).unwrap();
    send(&mut harness, DeleteMessage::Ask(document));
    assert!(harness.status().ends_with("請先開啟並儲存或捨棄後再刪除"));
    assert!(harness.status().contains(" 有未存的草稿，"));
}
