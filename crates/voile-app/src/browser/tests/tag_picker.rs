use std::fmt::Write;
use std::fs;
use std::path::PathBuf;

use iced::{Point, Rectangle, Size, mouse};
use iced_test::selector::Candidate;
use iced_test::simulator::Simulator;
use voile_core::link::HistoryEntry;

use super::harness::{Files, Harness, double_click_elapsed};
use super::icons::icons;
use super::search::{settings, with_libraries};
use super::split::{block_bounds, button, click, shown, split};
use super::tagging::{on_disk, shows, source, tag};
use crate::browser::library::LibraryMessage;
use crate::browser::split::SplitMessage;
use crate::browser::tagging::{TagMessage, input_id};
use crate::browser::watching::Event as Watched;
use crate::browser::{Browser, Message};
use crate::conflict::Prompt;
use crate::editor;
use crate::i18n::split::Split;
use crate::theme::Icon;

pub(super) const WINDOW: Size = Size::new(1000.0, 700.0);
const PANEL_WIDTH: f32 = 260.0;

pub(super) fn shelf(files: &Files, source: &str) -> (Harness, PathBuf) {
    let path = files.write("books/a.md", source);
    files.write("books/b.md", "---\ntags: [Rust, 筆記]\n---\n# 乙\n");
    files.write("books/c.md", "---\ntags: [Rust, 設計]\n---\n# 丙\n");
    let mut harness = with_libraries(files, std::slice::from_ref(&path), &["books"]);
    let task = harness.browser.refresh_tags();
    harness.drive(task);
    (harness, path)
}

pub(super) fn open(harness: &mut Harness) {
    let plus = plus(&harness.browser);
    click(harness, plus.center());
    assert!(harness.browser.tagging.is_open());
}

fn plus(browser: &Browser) -> Rectangle {
    let bar = icons(browser, Icon::Tag)[0].center_y();
    icons(browser, Icon::Plus)
        .into_iter()
        .find(|icon| (icon.center_y() - bar).abs() < 40.0 && icon.y > 60.0)
        .expect("標籤列有「+」")
}

pub(super) fn input(browser: &Browser, window: Size) -> Option<Rectangle> {
    let mut found = None;
    let mut ui = Simulator::with_size(settings(), window, browser.view());
    let _ = ui.find(|candidate: Candidate<'_>| -> Option<()> {
        if candidate.id() == Some(&input_id()) {
            found = Some(candidate.bounds());
        }
        None
    });
    found
}

fn row(browser: &Browser, name: &str) -> Point {
    let left = input(browser, WINDOW).expect("小視窗開著");
    let mut found = None;
    let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
    let _ = ui.find(|candidate: Candidate<'_>| -> Option<()> {
        if let Candidate::Text { content, .. } = &candidate
            && *content == name
            && candidate.bounds().y > left.y + left.height
            && candidate.bounds().x >= left.x
        {
            found = Some(candidate.bounds().center());
        }
        None
    });
    found.unwrap_or_else(|| panic!("清單有「{name}」"))
}

fn click_row(harness: &mut Harness, name: &str) {
    let at = row(&harness.browser, name);
    click(harness, at);
}

fn changed(harness: &mut Harness, path: &std::path::Path) {
    harness.send(Message::Watch(Watched::Changed(vec![path.to_path_buf()])));
}

#[test]
fn the_plus_opens_a_window_that_takes_no_room() {
    let files = Files::new();
    let (mut harness, _) = shelf(&files, "# 文件\n\n本文\n");
    assert_eq!(input(&harness.browser, WINDOW), None);
    let plus = plus(&harness.browser);
    let before = icons(&harness.browser, Icon::Archive);
    let page = harness.layout();
    open(&mut harness);
    let field = input(&harness.browser, WINDOW).expect("有輸入框");
    assert!(field.y > plus.y + plus.height);
    assert_eq!(icons(&harness.browser, Icon::Archive), before);
    assert_eq!(harness.layout().scroll_y.to_bits(), page.scroll_y.to_bits());
    for size in [Size::new(420.0, 700.0), Size::new(1000.0, 260.0)] {
        let field = input(&harness.browser, size).expect("有輸入框");
        assert!(field.x >= 0.0 && field.x + field.width <= size.width);
        assert!(field.y >= 0.0 && field.y + field.height <= size.height);
    }
}

#[test]
fn a_plus_near_the_right_edge_keeps_the_window_inside() {
    let files = Files::new();
    let tags = "甲".repeat(17) + ", " + &"乙".repeat(17);
    let (mut harness, _) = shelf(&files, &format!("---\ntags: [{tags}]\n---\n# 文件\n"));
    let plus = plus(&harness.browser);
    assert!(plus.x > WINDOW.width - PANEL_WIDTH, "{plus:?}");
    open(&mut harness);
    let field = input(&harness.browser, WINDOW).expect("有輸入框");
    assert!(field.x + field.width <= WINDOW.width);
}

#[test]
fn clicking_tags_adds_and_removes_them_while_the_window_stays() {
    let files = Files::new();
    let original = "---\ntags: [筆記]\n---\n# 文件\n\n本文\n";
    let (mut harness, path) = shelf(&files, original);
    open(&mut harness);
    let field = harness.input_method_cursor().expect("輸入框有焦點");
    let steps = [
        ("Rust", "[筆記, Rust]"),
        ("設計", "[筆記, Rust, 設計]"),
        ("筆記", "[Rust, 設計]"),
    ];
    let rows = steps.map(|(name, tags)| (row(&harness.browser, name), tags));
    for (at, tags) in rows {
        click(&mut harness, at);
        let expected = format!("---\ntags: {tags}\n---\n# 文件\n\n本文\n");
        assert_eq!(on_disk(&path), expected);
        assert_eq!(source(&harness), expected);
        assert!(harness.browser.tagging.is_open());
    }
    for _ in 0..3 {
        changed(&mut harness, &path);
    }
    assert_eq!(harness.prompt(), None);
    assert!(!harness.status().contains("外部修改"));
    assert_eq!(harness.input_method_cursor(), Some(field));
    let _ = row(&harness.browser, "筆記");
    for tags in ["[筆記, Rust, 設計]", "[筆記, Rust]", "[筆記]"] {
        harness.send(Message::Editor(editor::Message::Undo));
        assert!(source(&harness).contains(&format!("tags: {tags}\n")));
    }
    assert_eq!(source(&harness), original);
}

#[test]
fn typed_tags_use_the_spelling_the_libraries_already_have() {
    let files = Files::new();
    let (mut harness, path) = shelf(&files, "# 文件\n");
    open(&mut harness);
    tag(&mut harness, TagMessage::Input("RUST".to_owned()));
    assert!(!shows(&harness.browser, "新增「RUST」"));
    tag(&mut harness, TagMessage::Submit);
    assert_eq!(on_disk(&path), "---\ntags: [Rust]\n---\n# 文件\n");
    assert_eq!(harness.browser.tagging.typed(), Some(""));
    tag(&mut harness, TagMessage::Input("rust".to_owned()));
    tag(&mut harness, TagMessage::Submit);
    assert_eq!(on_disk(&path), "---\ntags: [Rust]\n---\n# 文件\n");
    assert_eq!(harness.status(), "已經有標籤「Rust」");

    let several = "rust 新的、「科幻 小說」";
    tag(&mut harness, TagMessage::Input(several.to_owned()));
    click_row(&mut harness, "新增「新的」「科幻 小說」");
    let tagged = "---\ntags: [Rust, 新的, 科幻 小說]\n---\n# 文件\n";
    assert_eq!(on_disk(&path), tagged);
    harness.send(Message::Editor(editor::Message::Undo));
    assert_eq!(source(&harness), "---\ntags: [Rust]\n---\n# 文件\n");
}

#[test]
fn an_empty_shelf_explains_and_still_takes_a_new_tag() {
    let files = Files::new();
    let path = files.write("books/a.md", "# 文件\n");
    let mut harness = with_libraries(&files, std::slice::from_ref(&path), &["books"]);
    let note = "還沒有任何標籤，輸入名稱後按 Enter 新增。";
    open(&mut harness);
    assert!(shows(&harness.browser, note));
    tag(&mut harness, TagMessage::Input("第一個".to_owned()));
    assert!(!shows(&harness.browser, note));
    click_row(&mut harness, "新增「第一個」");
    assert_eq!(on_disk(&path), "---\ntags: [第一個]\n---\n# 文件\n");
    assert!(harness.browser.tagging.is_open());
}

#[test]
fn a_click_outside_only_closes_the_window() {
    let files = Files::new();
    let wide = "很長的一行文字".repeat(6);
    let document = format!("[{wide}](b.md)\n\n{wide}\n");
    let (mut harness, _) = shelf(&files, &document);
    let id = harness.active().id;
    let blocks = [0, 1].map(|index| {
        let bounds = block_bounds(&mut harness, id, index);
        Point::new(bounds.x + 500.0, bounds.center_y())
    });
    for at in blocks {
        open(&mut harness);
        button(
            &mut harness,
            at,
            mouse::Event::ButtonPressed(mouse::Button::Left),
        );
        button(
            &mut harness,
            at,
            mouse::Event::ButtonReleased(mouse::Button::Left),
        );
        harness.interact(&[double_click_elapsed()], mouse::Cursor::Available(at));
        assert!(!harness.browser.tagging.is_open());
        assert!(!harness.loaded().editor.is_editing());
        assert!(harness.active_path().ends_with("a.md"));
    }
    open(&mut harness);
    let again = plus(&harness.browser).center();
    click(&mut harness, again);
    assert!(!harness.browser.tagging.is_open());
    click(&mut harness, blocks[0]);
    assert!(harness.active_path().ends_with("b.md"));
}

#[test]
fn switching_tabs_or_opening_a_dialog_closes_the_window() {
    let files = Files::new();
    let (mut harness, _) = shelf(&files, "# 文件\n");
    let other = files.path("books/b.md");
    harness.send(Message::FilesChosen(vec![other]));
    let first = harness.browser.tabs[0].id;
    let closing = [
        Message::TabPressed(first),
        Message::CycleTab { forward: true },
        Message::Library(LibraryMessage::Open),
        Message::Menu(crate::browser::menu::MenuMessage::Open),
        Message::Reload,
        Message::NewTab,
    ];
    for message in closing {
        harness.send(Message::CloseDialog);
        harness.browser.menu = false;
        open(&mut harness);
        harness.send(message.clone());
        assert!(!harness.browser.tagging.is_open(), "{message:?}");
    }
}

#[test]
fn a_card_on_the_tab_closes_the_window_and_disables_the_plus() {
    let files = Files::new();
    let (mut harness, path) = shelf(&files, "# 文件\n\n本文\n");
    harness.type_at_start(1, "改");
    open(&mut harness);
    click_row(&mut harness, "Rust");
    assert_eq!(on_disk(&path), "# 文件\n\n本文\n");
    assert_eq!(harness.status(), "已新增標籤「Rust」，儲存後才會寫入檔案");
    assert!(harness.browser.tagging.is_open());
    fs::write(&path, "# 別的程式\n").unwrap();
    changed(&mut harness, &path);
    assert_eq!(
        harness.prompt(),
        Some(Prompt::SaveConflict { closing: false })
    );
    assert!(!harness.browser.tagging.is_open());
    let at = plus(&harness.browser).center();
    click(&mut harness, at);
    assert!(!harness.browser.tagging.is_open());
}

#[test]
fn locked_tabs_can_be_tagged_from_the_window() {
    let files = Files::new();
    let (mut harness, path) = shelf(&files, "# 文件\n");
    harness.send(Message::ToggleLock);
    open(&mut harness);
    click_row(&mut harness, "設計");
    assert_eq!(on_disk(&path), "---\ntags: [設計]\n---\n# 文件\n");
    assert!(harness.active().is_locked());
}

#[test]
fn only_one_side_of_a_split_has_the_window() {
    let files = Files::new();
    let (mut harness, path) = shelf(&files, "# 文件\n\n本文\n");
    harness.send(Message::FilesChosen(vec![files.path("books/b.md")]));
    harness.send(split(SplitMessage::Toggle));
    let [left, right] = shown(&harness).expect("已分割");
    for side in [left, right, left] {
        let open = Message::Tagging(TagMessage::Open);
        harness.send(Message::On(side, Box::new(open)));
        assert_eq!(harness.browser.active, Some(side));
        assert!(harness.browser.tagging.is_open());
        assert!(input(&harness.browser, WINDOW).is_some());
    }
    let field = input(&harness.browser, WINDOW).expect("有輸入框");
    assert!(field.x < WINDOW.width / 2.0);
    let picked = harness.browser.active_tab().unwrap().path().to_path_buf();
    click_row(&mut harness, "設計");
    assert!(on_disk(&picked).contains("設計"));
    assert!(picked == path || picked.ends_with("b.md"));
    harness.send(split(SplitMessage::Switch));
    assert!(!harness.browser.tagging.is_open());
}

#[test]
fn an_unsaved_twin_still_refuses_tags() {
    let files = Files::new();
    let (mut harness, path) = shelf(&files, "# 文件\n\n本文\n");
    let _ = harness
        .browser
        .insert_tab(HistoryEntry::new(path.clone(), None));
    harness.send(split(SplitMessage::Toggle));
    harness.type_at_start(1, "改");
    harness.send(split(SplitMessage::Switch));
    open(&mut harness);
    click_row(&mut harness, "Rust");
    assert_eq!(harness.status(), Split::HeldByTwin.to_string());
    assert_eq!(on_disk(&path), "# 文件\n\n本文\n");
}

#[test]
fn a_long_list_scrolls_to_the_chosen_tag() {
    let files = Files::new();
    let mut many = String::new();
    for index in 0..60 {
        write!(many, "標{index:02}, ").unwrap();
    }
    let (mut harness, _) = shelf(&files, "# 文件\n");
    files.write("books/d.md", &format!("---\ntags: [{many}]\n---\n"));
    super::search::index(&harness);
    let task = harness.browser.refresh_tags();
    harness.drive(task);
    open(&mut harness);
    let field = input(&harness.browser, WINDOW).expect("有輸入框");
    let bottom = Point::new(
        field.center_x(),
        field.y + field.height + 8.0 + 280.0 - 14.0,
    );
    tag(&mut harness, TagMessage::Step { forward: false });
    click(&mut harness, bottom);
    assert!(source(&harness).contains("tags: [設計]"));
    tag(&mut harness, TagMessage::Step { forward: true });
    let top = Point::new(field.center_x(), field.y + field.height + 8.0 + 14.0);
    click(&mut harness, top);
    assert!(source(&harness).contains("tags: [設計, Rust]"));
}

#[test]
fn a_long_tag_keeps_its_remove_button_in_a_narrow_half() {
    let files = Files::new();
    let long = "很長的標籤".repeat(10);
    let (mut harness, _) = shelf(&files, &format!("---\ntags: [{long}]\n---\n# 文件\n"));
    harness.send(Message::FilesChosen(vec![files.path("books/b.md")]));
    harness.send(split(SplitMessage::Toggle));
    let closes = icons(&harness.browser, Icon::Close);
    assert!(closes.len() >= 7, "{closes:?}");
    assert!(closes.iter().all(|close| close.width > 15.0), "{closes:?}");
}
