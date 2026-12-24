use std::fs;
use std::path::PathBuf;

use iced::Element;
use iced::keyboard::Modifiers;
use iced::keyboard::key::Named;
use iced::widget::operation;

use voile_core::diff::Side;
use voile_core::document::Document;
use voile_core::language::Reason;

use super::completion::press;
use super::harness::{Files, Harness};
use super::language::{assert_translated, leftovers, texts};
use super::links::in_library;
use super::marking::select_blocks;
use super::search::with_libraries;
use super::source_menu::{Kind, open, right_click};
use super::tag_picker;
use crate::browser::find::FindMessage;
use crate::browser::links::{LinkMessage, RelocateMessage};
use crate::browser::marking::{MarkMessage, marking};
use crate::browser::menu::MenuMessage;
use crate::browser::mode::Mode;
use crate::browser::sidebar::SidebarMessage;
use crate::browser::sidebar::context::{TreeMenuMessage, TreeTarget};
use crate::browser::split::SplitMessage;
use crate::browser::tab::TabId;
use crate::browser::tab_menu::{TabAction, TabMenuMessage};
use crate::browser::watching::Event;
use crate::browser::{Browser, Message};
use crate::conflict::{self, Choice, Prompt};
use crate::i18n::{is_chinese, set_pseudo};
use crate::render::{self, Zoom};

const LATER: [&str; 13] = [
    "反向連結",
    "反向連結（",
    "沒有其他文件連到這裡。",
    "無法查詢反向連結：",
    "斷鏈（",
    "已選 0 份",
    "全選目前結果",
    "清除選取",
    "搬移選取的段落…",
    "搬移這個段落…",
    "搬移這一節…",
    "拆分這份文件…",
    "把其他文件合併到這裡…",
];

fn is_later(text: &str, later: &str) -> bool {
    text == later || (later.ends_with(['：', '（']) && text.starts_with(later))
}

pub(super) fn assert_status_translated(harness: &Harness, chinese: &str) {
    set_pseudo(false);
    let before = harness.status();
    assert!(before.starts_with(chinese), "{before}");
    set_pseudo(true);
    let after = harness.status();
    set_pseudo(false);
    assert!(
        after.contains('¤') && !after.contains(is_chinese),
        "{after}"
    );
}

pub(super) fn assert_view_translated<'a, M: 'a>(chinese: &str, view: impl Fn() -> Element<'a, M>) {
    set_pseudo(false);
    let before = texts(view());
    assert!(before.contains(&chinese.to_owned()), "{before:?}");
    set_pseudo(true);
    assert_translated(chinese, view());
    set_pseudo(false);
}

fn edited(files: &Files) -> (PathBuf, Harness) {
    let path = files.write(
        "a.md",
        "# One\n\ntwo\n\nthree\n\nfour\n\nfive\n\nsix\n\nseven\n",
    );
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.type_at_start(1, "mine ");
    (path, harness)
}

fn card(prompt: &Prompt) -> Element<'_, Choice> {
    conflict::view(prompt, "a.md", Zoom::DEFAULT, false)
}

#[test]
fn every_question_on_a_tab_changes_language() {
    let files = Files::new();
    let path = files.write("books/a.md", "# One\n");
    files.write("books/b.md", "[one](a.md)\n");
    let mut harness = in_library(&files, std::slice::from_ref(&path));
    let chosen = RelocateMessage::Chosen {
        tab: harness.active().id,
        from: path,
        to: Some(files.path("books/c.md")),
    };
    harness.send(Message::Links(LinkMessage::Relocate(chosen)));
    let mut moving = harness.prompt().expect("要確認移動");
    let Prompt::Move(plan) = &mut moving else {
        panic!("要確認移動");
    };
    for name in ["books/x.md", "books/y.md"] {
        let path = files.path(name);
        let missing = Document::open(&path).expect_err("沒有這個檔案");
        plan.unreadable.push((path, Reason::new(missing)));
    }
    let cards = [
        ("「a.md」有未存的變更", Prompt::Close),
        (
            "檔案在你編輯期間被修改過",
            Prompt::SaveConflict { closing: false },
        ),
        ("檔案已不存在", Prompt::SaveMissing { closing: false }),
        (
            "上次未存的變更與檔案不符",
            Prompt::DraftConflict {
                draft: String::new(),
            },
        ),
        ("改名／移動文件", moving),
    ];
    for (title, prompt) in &cards {
        assert_view_translated(title, || card(prompt));
    }
}

#[test]
fn the_comparison_changes_language() {
    let files = Files::new();
    let (path, mut harness) = edited(&files);
    fs::write(&path, "# One\n\ntheirs\n\nthree\n\nfour\n\nfive\n\nsix\n").unwrap();
    harness.send(Message::Save);
    harness.choose(Choice::Compare);
    let prompt = harness.prompt().expect("正在比對");
    for shown in ["比對「a.md」", "採用左邊", "（這一邊沒有這段）"] {
        assert_view_translated(shown, || card(&prompt));
    }
    harness.choose(Choice::PickAll(Side::Mine));
    let prompt = harness.prompt().expect("正在比對");
    assert_view_translated("已採用左邊", || card(&prompt));
    harness.choose(Choice::Apply);
    assert_status_translated(&harness, "已套用合併結果，確認後按 Ctrl+S 儲存：");
}

#[test]
fn closing_several_tabs_asks_in_the_current_language() {
    let files = Files::new();
    let (_, mut harness) = edited(&files);
    let ids: Vec<TabId> = harness.browser.tabs.iter().map(|tab| tab.id).collect();
    assert_view_translated("要關閉 1 個分頁嗎？", || {
        harness.browser.close_tabs_view(&ids)
    });
    harness.send(Message::Save);
    assert_status_translated(&harness, "已儲存");
}

#[test]
fn pages_that_cannot_be_shown_change_language() {
    let files = Files::new();
    fs::create_dir_all(files.path("folder")).unwrap();
    fs::write(files.path("binary.md"), [0xff, 0xfe, 0x00]).unwrap();
    let pages = [
        ("none.md", "檔案不存在，可能已被移動、改名或刪除。"),
        ("folder", "這是資料夾，不是 Markdown 檔案"),
        (
            "binary.md",
            "內容不是 UTF-8 文字，可能是圖片、執行檔等二進位檔案，或使用其他編碼（例如 Big5）。",
        ),
    ];
    for (name, detail) in pages {
        let harness = Harness::new(&[files.path(name)]);
        assert_view_translated(detail, || harness.browser.reading(harness.active(), true));
    }
}

#[test]
fn messages_about_modes_and_links_change_language() {
    let files = Files::new();
    let first = files.write("a.md", "# One\n\n[b](b.md)\n");
    let second = files.write("b.md", "# Two\n");
    let mut harness = Harness::new(&[first, second]);
    let ids: Vec<TabId> = harness.browser.tabs.iter().map(|tab| tab.id).collect();
    let active = harness.active().id;
    for (mode, text) in [
        (Mode::Locked, "此分頁已鎖定編輯"),
        (Mode::Edit, "已解除鎖定"),
        (Mode::Source, "原始文字：直接修改"),
        (Mode::Edit, "已切回編輯"),
    ] {
        harness.send(Message::SetMode(mode));
        assert_status_translated(&harness, text);
    }
    let other = ids.into_iter().find(|id| *id != active).expect("另一頁");
    for (mode, text) in [
        (Mode::Locked, "已鎖定分頁「"),
        (Mode::Edit, "已解除分頁「"),
        (Mode::Source, "分頁「"),
    ] {
        let _ = harness.browser.request_mode(other, mode);
        assert_status_translated(&harness, text);
    }
    for (link, text) in [
        ("#none", "這份文件裡找不到標題「#none」"),
        ("ftp:x", "不支援這種連結"),
    ] {
        let clicked = render::Message::LinkClicked(link.to_owned());
        harness.send(Message::Page(clicked));
        assert_status_translated(&harness, text);
    }
    let failed = std::io::Error::other("denied").into();
    harness.send(Message::ExternalOpened("x:y".to_owned(), Err(failed)));
    assert_status_translated(&harness, "無法開啟外部連結 x:y：denied");
}

#[test]
fn messages_about_files_changed_outside_change_language() {
    let files = Files::new();
    let path = files.write("a.md", "# One\n\ntwo\n");
    let drafts = files.path("drafts");
    let mut harness = Harness::with_drafts(std::slice::from_ref(&path), &drafts);
    let changed = Message::Watch(Event::Changed(vec![path.clone()]));
    fs::write(&path, "# One\n\ntheirs\n").unwrap();
    harness.send(changed.clone());
    assert_status_translated(&harness, "檔案已被外部修改，已重新載入：");
    harness.type_at_start(1, "mine ");
    fs::write(&path, "# One\n\nagain\n").unwrap();
    harness.send(changed);
    assert_status_translated(&harness, "檔案已被外部修改，但有未存的變更：");
    fs::remove_file(&path).unwrap();
    harness.choose(Choice::Compare);
    assert_status_translated(&harness, "無法比對：");
}

pub(super) fn assert_window_translated(harness: &Harness, chinese: &[&str]) {
    set_pseudo(false);
    let before = texts(harness.browser.view());
    for text in chinese {
        assert!(before.contains(&(*text).to_owned()), "{text}：{before:?}");
    }
    set_pseudo(true);
    let mut after = leftovers(harness.browser.view());
    set_pseudo(false);
    after.retain(|text| !LATER.iter().any(|later| is_later(text, later)));
    assert_eq!(after, Vec::<String>::new());
}

#[test]
fn the_welcome_page_and_the_empty_sidebar_change_language() {
    let harness = Harness::new(&[]);
    assert_view_translated("書庫", || harness.browser.sidebar_view());
    assert_window_translated(
        &harness,
        &[
            "開啟檔案…",
            "還沒有書庫。新增書庫後，這裡會列出其中的 Markdown 文件。",
        ],
    );
}

#[test]
fn every_menu_changes_language_while_it_is_open() {
    let files = Files::new();
    let path = files.write("books/sub/a.md", "# One\n\ntwo three\n");
    let mut harness = with_libraries(&files, std::slice::from_ref(&path), &["books"]);
    let task = harness.browser.refresh_tree();
    harness.drive(task);
    harness.send(Message::Menu(MenuMessage::Open));
    assert_window_translated(&harness, &["左右對照", "關於", "書庫"]);
    harness.send(Message::Menu(MenuMessage::Close));
    let id = harness.active().id;
    harness.send(Message::TabMenu(TabMenuMessage::Open(id)));
    assert_window_translated(&harness, &["關閉其他分頁", "鎖定編輯", "加入書籤"]);
    harness.send(Message::TabMenu(TabMenuMessage::Close));
    let library = harness.browser.libraries.entries()[0].id().clone();
    let tree = |message| Message::Sidebar(SidebarMessage::Menu(message));
    for (target, label) in [
        (TreeTarget::Blank, "管理書庫…"),
        (TreeTarget::Shelf(library), "全部收合"),
        (TreeTarget::Folder(files.path("books/sub")), "新增資料夾…"),
        (TreeTarget::Document(path), "重新命名…"),
    ] {
        harness.send(tree(TreeMenuMessage::Open(target)));
        assert_window_translated(&harness, &[label]);
        harness.send(tree(TreeMenuMessage::Close));
    }
}

#[test]
fn the_text_menus_change_language() {
    let files = Files::new();
    let mut harness = open(&files, "one two\n\n# Three\n", Kind::Block(0));
    right_click(&mut harness, Kind::Block(0));
    assert_window_translated(&harness, &["剪下", "全選"]);
    let path = files.write("b.md", "one two\n\n# Three\n");
    let mut harness = Harness::new(&[path]);
    select_blocks(&mut harness, (0, 0), (0, 3));
    right_click(&mut harness, Kind::Block(0));
    assert_window_translated(&harness, &["在書庫搜尋選取的文字", "防窺", "粗體"]);
    select_blocks(&mut harness, (1, 0), (1, 3));
    harness.send(marking(MarkMessage::Private));
    assert_status_translated(&harness, "標題不能使用防窺");
}

#[test]
fn messages_from_the_menus_change_language() {
    let files = Files::new();
    let path = files.write("a.md", "# One\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    let id = harness.active().id;
    let pick = |action| Message::TabMenu(TabMenuMessage::Pick(id, action));
    harness.send(pick(TabAction::CopyLink));
    assert_status_translated(&harness, "已複製連結：");
    harness.send(Message::Sidebar(SidebarMessage::Reveal(path.clone())));
    assert_status_translated(&harness, "檔案樹裡還沒有這份文件");
    fs::remove_file(&path).unwrap();
    harness.send(pick(TabAction::ShowInExplorer));
    assert_status_translated(&harness, "檔案已不存在：");
    let failed = std::io::Error::other("denied").into();
    harness.send(Message::TabMenu(TabMenuMessage::Explored(Err(failed))));
    assert_status_translated(&harness, "無法開啟檔案總管：denied");
}

#[test]
fn finding_and_comparing_side_by_side_change_language() {
    let files = Files::new();
    let path = files.write("a.md", "# One\n\ntwo two\n");
    let mut harness = Harness::new(&[path]);
    harness.send(Message::Find(FindMessage::Open));
    harness.send(Message::Find(FindMessage::Changed("two".to_owned())));
    assert_window_translated(&harness, &["第 1／2 處"]);
    harness.send(Message::Find(FindMessage::Changed("none".to_owned())));
    assert_window_translated(&harness, &["找不到"]);
    harness.send(Message::SetMode(Mode::Source));
    harness.send(Message::Find(FindMessage::Open));
    assert_status_translated(&harness, "原始文字不能頁內搜尋");
    harness.send(Message::Split(SplitMessage::Toggle));
    assert_window_translated(&harness, &["新分頁"]);
}

#[test]
fn the_address_completion_changes_language_while_it_is_open() {
    let files = Files::new();
    let path = files.write("books/a.md", "# One\n");
    let missing = format!("找不到這個資料夾：{}", files.path("books/none").display());
    let mut harness = Harness::new(&[path]);
    harness.drive(operation::focus(Browser::address_id()));
    for (typed, note) in [
        ("zzz", "沒有符合的資料夾或 Markdown 檔"),
        ("#zzz", "沒有符合的章節"),
        ("none\\a", &missing),
    ] {
        harness.send(Message::AddressChanged(typed.to_owned()));
        press(&mut harness, Named::Tab, Modifiers::empty());
        assert_window_translated(&harness, &[note]);
    }
}

#[test]
fn texts_in_the_tag_picker_can_be_collected() {
    let files = Files::new();
    let (mut harness, _) = tag_picker::shelf(&files, "# One\n");
    assert!(!texts(harness.browser.view()).contains(&"Rust".to_owned()));
    tag_picker::open(&mut harness);
    assert!(texts(harness.browser.view()).contains(&"Rust".to_owned()));
}
