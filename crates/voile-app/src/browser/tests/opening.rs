use std::fs;

use iced::keyboard::Modifiers;

use super::harness::{Files, Harness};
use crate::browser::Message;
use crate::browser::tab::Content;
use crate::render;

fn click(harness: &mut Harness, target: &str) {
    harness.send(Message::Page(render::Message::LinkClicked(
        target.to_owned(),
    )));
}

fn failure(harness: &Harness) -> String {
    match &harness.active().content {
        Content::Failed(reason) => reason.clone(),
        Content::Page(_) => panic!("應顯示無法開啟，卻載入了文件"),
        Content::Missing { .. } => panic!("應顯示無法開啟，卻是找不到"),
        Content::Library => panic!("應顯示無法開啟，卻是書庫分頁"),
        Content::Search(_) => panic!("應顯示無法開啟，卻是搜尋分頁"),
        Content::Blank => panic!("應顯示無法開啟，卻是新分頁"),
        Content::Bookmarks(_) => panic!("應顯示無法開啟，卻是書籤分頁"),
        Content::Outline(_) => panic!("應顯示無法開啟，卻是大綱分頁"),
    }
}

fn source(harness: &Harness) -> &str {
    harness.loaded().document.source()
}

#[test]
fn files_the_user_opens_are_read_as_markdown_whatever_their_extension() {
    let files = Files::new();
    let text = files.write("筆記.txt", "# 文字檔\n\n[連結](a.md)\n");
    let bare = files.write("README", "# 沒有副檔名\n");
    let dropped = files.write("dropped.log", "拖進來的\n");
    let chosen = files.write("chosen.TXT", "選的\n");
    let handed = files.write("handed.text", "轉交的\n");
    let mut harness = Harness::new(&[text.clone(), bare.clone()]);
    assert_eq!(source(&harness), "# 文字檔\n\n[連結](a.md)\n");
    harness.send(Message::CycleTab { forward: true });
    assert_eq!(source(&harness), "# 沒有副檔名\n");

    harness.send(Message::FileDropped(dropped));
    assert_eq!(source(&harness), "拖進來的\n");
    harness.send(Message::FilesChosen(vec![chosen]));
    assert_eq!(source(&harness), "選的\n");
    harness.send(Message::HandedOver(vec![handed]));
    assert_eq!(source(&harness), "轉交的\n");
    harness.browser.address = files.path("README").display().to_string();
    harness.send(Message::AddressSubmitted);
    assert_eq!(source(&harness), "# 沒有副檔名\n");
    harness.send(Message::Reload);
    assert_eq!(source(&harness), "# 沒有副檔名\n");
}

#[test]
fn binary_files_show_why_they_cannot_be_opened() {
    let files = Files::new();
    let image = files.path("picture.png");
    fs::write(
        &image,
        [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0xff, 0x00],
    )
    .unwrap();
    let utf16 = files.path("unicode.txt");
    fs::write(&utf16, [0xff, 0xfe, b'a', 0x00]).unwrap();
    let mut harness = Harness::new(&[image]);
    assert!(
        failure(&harness).contains("不是 UTF-8 文字"),
        "{}",
        failure(&harness)
    );
    harness.send(Message::FileDropped(utf16));
    assert!(
        failure(&harness).contains("不是 UTF-8 文字"),
        "{}",
        failure(&harness)
    );
    harness.send(Message::FileDropped(files.path("")));
    assert!(
        failure(&harness).contains("資料夾"),
        "{}",
        failure(&harness)
    );
}

#[test]
fn links_to_other_files_still_refuse_anything_but_markdown() {
    let files = Files::new();
    let start = files.write("start.md", "[文字](notes.txt)\n");
    files.write("notes.txt", "# 文字\n");
    let mut harness = Harness::new(std::slice::from_ref(&start));
    click(&mut harness, "notes.txt");
    assert!(
        failure(&harness).contains("不是 Markdown"),
        "{}",
        failure(&harness)
    );
    harness.send(Message::Reload);
    assert!(failure(&harness).contains("不是 Markdown"));
    harness.send(Message::Back);
    assert_eq!(harness.active_path(), start);
    harness.send(Message::Forward);
    assert!(failure(&harness).contains("不是 Markdown"));

    harness.send(Message::Back);
    harness.send(Message::ModifiersChanged(Modifiers::CTRL));
    click(&mut harness, "notes.txt");
    harness.send(Message::ModifiersChanged(Modifiers::default()));
    harness.send(Message::CycleTab { forward: true });
    assert!(failure(&harness).contains("不是 Markdown"));
}

#[test]
fn anchors_inside_a_text_file_the_user_opened_keep_it_open() {
    let files = Files::new();
    let text = files.write("notes.txt", "[往下](#尾聲)\n\n# 尾聲\n");
    files.write("other.txt", "# 另一份\n");
    let mut harness = Harness::new(std::slice::from_ref(&text));
    click(&mut harness, "#尾聲");
    assert_eq!(harness.active().history.entries().len(), 2);
    assert_eq!(source(&harness), "[往下](#尾聲)\n\n# 尾聲\n");
    harness.send(Message::Reload);
    assert!(harness.active().content.loaded().is_some());
    click(&mut harness, "other.txt");
    assert!(failure(&harness).contains("不是 Markdown"));
}

#[test]
fn text_files_reopen_after_a_restart_but_linked_ones_stay_refused() {
    let files = Files::new();
    let session = files.path("config/session.json");
    let drafts = files.path("config/drafts");
    let text = files.write("notes.txt", "[另一份](other.txt)\n");
    files.write("other.txt", "# 另一份\n");
    let mut first = Harness::with_stores(std::slice::from_ref(&text), &drafts, Some(&session));
    click(&mut first, "other.txt");
    first.send(Message::CloseRequested);
    drop(first);

    let mut second = Harness::with_stores(&[], &drafts, Some(&session));
    assert!(failure(&second).contains("不是 Markdown"));
    second.send(Message::Back);
    assert_eq!(source(&second), "[另一份](other.txt)\n");
}

#[test]
fn the_not_found_page_mentions_a_waiting_draft() {
    let files = Files::new();
    let path = files.write("a.md", "段落\n");
    let drafts = files.path("drafts");
    let mut first = Harness::with_drafts(std::slice::from_ref(&path), &drafts);
    first.type_at_start(0, "未存的");
    first.send(Message::CloseRequested);
    drop(first);
    fs::remove_file(&path).unwrap();

    let reopened = Harness::with_drafts(std::slice::from_ref(&path), &drafts);
    assert!(matches!(
        reopened.active().content,
        Content::Missing { draft: true }
    ));
    let plain = Harness::new(&[files.path("沒有草稿.md")]);
    assert!(matches!(
        plain.active().content,
        Content::Missing { draft: false }
    ));
}

#[test]
fn tabs_with_the_same_file_name_show_their_folders() {
    let files = Files::new();
    let work = files.write("工作/README.md", "# 工作\n");
    let home = files.write("私人/README.md", "# 私人\n");
    let other = files.write("其他.md", "# 其他\n");
    let mut harness = Harness::new(&[work.clone(), home, other]);
    harness.send(Message::FilesChosen(vec![work]));
    harness.send(Message::CycleTab { forward: true });
    let labels: Vec<String> = harness
        .browser
        .tabs
        .iter()
        .map(|tab| harness.browser.marked_label(tab))
        .collect();
    assert_eq!(
        labels,
        [
            "README.md · 工作",
            "README.md · 私人",
            "其他.md",
            "README.md · 工作"
        ]
    );
    assert_eq!(harness.browser.title(), "README.md · 工作 — Voile Visitor");
    harness.send(Message::CloseTab(harness.browser.tabs[1].id));
    assert_eq!(harness.browser.title(), "README.md — Voile Visitor");
}
