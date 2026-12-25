use std::fs;
use std::path::PathBuf;

use super::harness::{Files, Harness};
use super::language_window::{assert_status_translated, assert_window_translated};
use super::links::{in_library, index_changed};
use super::repair::{form, open_from_list, options, repair};
use crate::browser::Message;
use crate::browser::library::LibraryMessage;
use crate::browser::links::{LinkMessage, RelocateMessage, RepairMessage};
use crate::conflict::Choice;

fn move_to(harness: &mut Harness, to: PathBuf) {
    let chosen = RelocateMessage::Chosen {
        tab: harness.active().id,
        from: harness.active_path(),
        to: Some(to),
    };
    harness.send(Message::Links(LinkMessage::Relocate(chosen)));
}

#[test]
fn backlinks_change_language() {
    let files = Files::new();
    let linked = files.write("books/a.md", "# One\n");
    files.write("books/b.md", "[one](a.md)\n");
    let harness = in_library(&files, &[linked]);
    assert_window_translated(&harness, &["反向連結（1）", "b.md　1 個連結"]);
    let files = Files::new();
    let alone = files.write("books/b.md", "[one](a.md)\n");
    let harness = in_library(&files, &[alone]);
    assert_window_translated(&harness, &["反向連結（0）", "沒有其他文件連到這裡。"]);
}

#[test]
fn the_list_of_broken_links_changes_language() {
    let files = Files::new();
    files.write("books/a.md", "# One\n");
    files.write("books/b.md", "[gone](gone.md) [part](a.md#none)\n");
    let mut harness = in_library(&files, &[]);
    harness.send(Message::Library(LibraryMessage::Open));
    assert_window_translated(&harness, &["斷鏈（…）"]);
    let id = index_changed(&mut harness);
    harness.send(Message::Links(LinkMessage::ToggleBroken(id)));
    assert_window_translated(
        &harness,
        &["斷鏈（2）", "找不到檔案", "找不到標題", "修復…"],
    );
    files.write("books/b.md", "none\n");
    index_changed(&mut harness);
    assert_window_translated(&harness, &["斷鏈（0）", "沒有斷掉的連結。"]);
}

#[test]
fn repairing_links_changes_language_at_every_step() {
    let files = Files::new();
    let paths = ["a.md", "b.md", "c.md"]
        .map(|name| files.write(&format!("books/{name}"), "[x](old.md#part)\n"));
    files.write("books/old2.md", "# New\n");
    let mut harness = in_library(&files, &[paths[1].clone()]);
    harness.type_at_start(0, "mine");
    harness.send(Message::Escape);
    open_from_list(&mut harness, 0);
    assert!(options(&harness).target.heading.is_none());
    assert_window_translated(
        &harness,
        &[
            "修復連結",
            "找不到檔案「old.md」",
            "改連到哪一份文件？",
            "書庫裡有 3 個連結連到這裡，會一起修復。寫入前會先列出來讓你確認。",
            "建立缺少的文件…",
            "在連結指向的位置建立空白文件，連結不用改。",
            "取消",
        ],
    );
    repair(&mut harness, RepairMessage::AskCreate);
    assert_window_translated(&harness, &["會建立這份空白文件：", "建立並開啟", "返回"]);
    repair(&mut harness, RepairMessage::Back);
    repair(&mut harness, RepairMessage::Pick(0));
    assert_window_translated(
        &harness,
        &[
            "改連到「old2.md」",
            "會更新 2 份文件中的 2 個連結，只改連結目標，連結文字不變：",
            "1 個連結",
            "不會更新的部分",
            "會直接寫入檔案，無法用 Ctrl+Z 復原。",
            "修復 2 個連結",
        ],
    );
    repair(&mut harness, RepairMessage::Include(0, false));
    repair(&mut harness, RepairMessage::Run);
    assert_window_translated(&harness, &["沒有更新的部分", "・a.md：沒有勾選", "完成"]);
    assert_status_translated(&harness, "已修復 1 份文件中的 1 個連結；2 份沒有更新");
}

#[test]
fn problems_while_repairing_change_language() {
    let files = Files::new();
    files.write("books/a.md", "[x](very/far/nothing.md)\n");
    let mut harness = in_library(&files, &[]);
    open_from_list(&mut harness, 0);
    assert_window_translated(
        &harness,
        &["書庫裡沒有檔名相同或相近的文件。要改連到別的檔案，請直接編輯連結。"],
    );
    repair(&mut harness, RepairMessage::AskCreate);
    assert_window_translated(&harness, &["這些資料夾還不存在，會一起建立："]);
    files.write("books/very/far/nothing.md", "");
    repair(&mut harness, RepairMessage::Create);
    let problem = form(&harness).problem.as_ref().expect("有原因").to_string();
    assert_window_translated(&harness, &[&problem]);
}

#[test]
fn moving_a_document_changes_language() {
    let files = Files::new();
    let path = files.write("books/a.md", "# One\n");
    let linking = files.write("books/b.md", "[one](a.md)\n");
    let start = || Message::Links(LinkMessage::Relocate(RelocateMessage::Start));
    let mut harness = Harness::new(&[]);
    harness.send(start());
    assert_status_translated(&harness, "沒有開啟的文件可以改名或移動");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.send(start());
    assert_status_translated(&harness, "只有書庫內的文件可以改名或移動");

    let mut harness = in_library(&files, &[path]);
    move_to(&mut harness, linking.clone());
    assert_status_translated(&harness, "無法改名／移動：");
    move_to(&mut harness, files.path("books/c.md"));
    harness.send(start());
    assert_status_translated(&harness, "請先處理分頁上的詢問卡片，再改名或移動");
    let text = fs::read_to_string(&linking).unwrap();
    fs::write(&linking, format!("{text}more\n")).unwrap();
    harness.choose(Choice::Move);
    assert_status_translated(
        &harness,
        "已移到 c.md，更新了 0 份文件中的 0 個連結；1 份文件",
    );
}
