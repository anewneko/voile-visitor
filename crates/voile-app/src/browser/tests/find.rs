use iced::keyboard::key::Named;
use iced::keyboard::{Key, Modifiers};
use iced_test::simulator::Simulator;

use super::harness::{Files, Harness, long_document};
use super::icons::click_icon;
use super::search::{settings, type_address, with_libraries};
use crate::browser::Message;
use crate::browser::find::{FindBar, FindMessage};
use crate::browser::input::shortcut;
use crate::browser::search::SearchMessage;
use crate::render::{self, MarkTarget, PieceKey, Selection, Spot};
use crate::theme::Icon;

const MIXED: &str = "---\ntitle: 關鍵字\n---\n\n# 關鍵字標題\n\n段落有 Rust 與 rust。\n\n\
| 欄 | 值 |\n|----|----|\n| 關鍵字 | x |\n\n```text\n關鍵字\n```\n";

fn send(harness: &mut Harness, message: FindMessage) {
    harness.send(Message::Find(message));
}

fn query(harness: &mut Harness, text: &str) {
    send(harness, FindMessage::Open);
    send(harness, FindMessage::Changed(text.to_owned()));
}

fn bar(harness: &Harness) -> &FindBar {
    &harness.active().find
}

fn label(harness: &Harness) -> String {
    bar(harness)
        .label()
        .map_or_else(String::new, |label| label.to_string())
}

fn open(contents: &str) -> (Files, Harness) {
    let files = Files::new();
    let path = files.write("a.md", contents);
    let harness = Harness::new(&[path]);
    (files, harness)
}

fn select_first_word(harness: &mut Harness, block: usize, end: usize) {
    let spot = |offset| Spot {
        key: PieceKey { block, piece: 0 },
        offset,
    };
    harness.send(Message::Page(render::Message::Select(Some(Selection {
        anchor: spot(0),
        focus: spot(end),
    }))));
}

#[test]
fn shortcuts_open_and_step_the_find_bar() {
    let key =
        |c: char, modifiers| shortcut(&Key::Character(c.to_string().into()), Some(c), modifiers);
    let named = |modifiers| shortcut(&Key::Named(Named::F3), None, modifiers);
    assert_eq!(
        key('f', Modifiers::COMMAND),
        Some(Message::Find(FindMessage::Open))
    );
    assert_eq!(
        named(Modifiers::empty()),
        Some(Message::Find(FindMessage::Step { forward: true }))
    );
    assert_eq!(
        named(Modifiers::SHIFT),
        Some(Message::Find(FindMessage::Step { forward: false }))
    );
}

#[test]
fn typing_marks_every_hit_in_the_rendered_text() {
    let (_files, mut harness) = open(MIXED);
    query(&mut harness, "關鍵字");
    assert!(bar(&harness).open);
    assert_eq!(bar(&harness).total(), 4);
    assert_eq!(label(&harness), "第 1／4 處");
    assert!(harness.loaded().page.has_marks());

    send(&mut harness, FindMessage::Changed("RUST".to_owned()));
    assert_eq!(bar(&harness).total(), 2);
    send(&mut harness, FindMessage::Changed("不存在".to_owned()));
    assert_eq!(label(&harness), "找不到");
}

#[test]
fn stepping_wraps_and_scrolls_to_the_current_hit() {
    let source = long_document("甲", &["關鍵字一", "關鍵字二", "關鍵字三"]);
    let (_files, mut harness) = open(&source);
    query(&mut harness, "關鍵字");
    assert_eq!(label(&harness), "第 1／3 處");
    let second = harness.heading_block("關鍵字二");
    send(&mut harness, FindMessage::Step { forward: true });
    assert_eq!(
        bar(&harness).current_target(),
        Some(MarkTarget {
            block: second,
            nth: 0
        })
    );
    let layout = harness.layout();
    let bounds = layout.blocks[second];
    assert!(bounds.top >= layout.scroll_y);
    assert!(bounds.top + bounds.height <= layout.scroll_y + layout.viewport_height);

    send(&mut harness, FindMessage::Submitted);
    send(&mut harness, FindMessage::Submitted);
    assert_eq!(label(&harness), "第 1／3 處");
    harness.send(Message::ModifiersChanged(Modifiers::SHIFT));
    send(&mut harness, FindMessage::Submitted);
    assert_eq!(label(&harness), "第 3／3 處");
    assert!(harness.top_block().0 > second);
}

#[test]
fn search_starts_from_the_visible_part_of_the_page() {
    let source = long_document("甲", &["關鍵字一", "關鍵字二", "關鍵字三"]);
    let (_files, mut harness) = open(&source);
    let second = harness.heading_block("關鍵字二");
    harness.scroll_to(second - 3);
    query(&mut harness, "關鍵字");
    assert_eq!(label(&harness), "第 2／3 處");
}

#[test]
fn escape_closes_the_bar_before_clearing_the_selection() {
    let (_files, mut harness) = open("關鍵字在這裡。\n\n第二段關鍵字。\n");
    query(&mut harness, "關鍵字");
    select_first_word(&mut harness, 1, 3);
    assert!(harness.loaded().page.has_selection());
    harness.send(Message::Escape);
    assert!(!bar(&harness).open);
    assert!(!harness.loaded().page.has_marks());
    assert!(harness.loaded().page.has_selection());
    harness.send(Message::Escape);
    assert!(!harness.loaded().page.has_selection());
}

#[test]
fn the_close_button_clears_the_marks_and_reopening_keeps_the_query() {
    let (_files, mut harness) = open("關鍵字。\n");
    query(&mut harness, "關鍵字");
    send(&mut harness, FindMessage::Close);
    assert!(!bar(&harness).open);
    assert!(!harness.loaded().page.has_marks());
    send(&mut harness, FindMessage::Open);
    assert_eq!(bar(&harness).query, "關鍵字");
    assert_eq!(label(&harness), "第 1／1 處");
}

#[test]
fn a_short_selection_fills_the_query() {
    let (_files, mut harness) = open("關鍵字在這裡，關鍵字又在這裡。\n");
    select_first_word(&mut harness, 0, "關鍵字".len());
    send(&mut harness, FindMessage::Open);
    assert_eq!(bar(&harness).query, "關鍵字");
    assert_eq!(label(&harness), "第 1／2 處");
}

#[test]
fn content_changes_recount_and_stay_near_the_current_hit() {
    let files = Files::new();
    let path = files.write("a.md", "一：關鍵字\n\n二：關鍵字\n\n三：關鍵字\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    query(&mut harness, "關鍵字");
    send(&mut harness, FindMessage::Step { forward: true });
    assert_eq!(label(&harness), "第 2／3 處");
    files.write(
        "a.md",
        "零：關鍵字\n\n一：關鍵字\n\n二：關鍵字\n\n三：關鍵字\n",
    );
    harness.send(Message::Reload);
    assert!(bar(&harness).open);
    assert_eq!(bar(&harness).total(), 4);
    assert_eq!(label(&harness), "第 2／4 處");
    assert!(harness.loaded().page.has_marks());
}

#[test]
fn each_tab_keeps_its_own_find_bar() {
    let files = Files::new();
    let a = files.write("a.md", "關鍵字。\n");
    let b = files.write("b.md", "別的內容。\n");
    let mut harness = Harness::new(&[a, b]);
    let first = harness.browser.tabs[0].id;
    let second = harness.browser.tabs[1].id;
    harness.send(Message::TabPressed(first));
    query(&mut harness, "關鍵字");
    harness.send(Message::TabPressed(second));
    assert!(!bar(&harness).open);
    harness.send(Message::TabPressed(first));
    assert!(bar(&harness).open);
    assert_eq!(label(&harness), "第 1／1 處");
}

#[test]
fn special_tabs_ignore_the_shortcut() {
    let mut harness = Harness::new(&[]);
    harness.send(Message::NewTab);
    send(&mut harness, FindMessage::Open);
    send(&mut harness, FindMessage::Step { forward: true });
    assert!(!bar(&harness).open);
}

#[test]
fn the_focused_input_keeps_ctrl_a_for_itself() {
    let (_files, mut harness) = open("關鍵字。\n\n第二段。\n");
    send(&mut harness, FindMessage::Open);
    harness.send(Message::SelectAllKey);
    assert!(!harness.loaded().page.has_selection());
}

#[test]
fn editing_closes_the_bar_and_ctrl_f_leaves_the_editor() {
    let (_files, mut harness) = open("關鍵字。\n\n第二段。\n");
    query(&mut harness, "關鍵字");
    harness.type_at_start(1, "新");
    assert!(!bar(&harness).open);
    assert!(!harness.loaded().page.has_marks());
    send(&mut harness, FindMessage::Open);
    assert!(!harness.loaded().editor.is_editing());
    assert!(bar(&harness).open);
    assert_eq!(label(&harness), "第 1／1 處");
}

#[test]
fn the_find_bar_replaces_search_marks_and_closing_clears_both() {
    let files = Files::new();
    files.write("books/a.md", "# 標題\n\n第一個關鍵字。\n\n第二個關鍵字。\n");
    let mut harness = with_libraries(&files, &[], &["books"]);
    type_address(&mut harness, "關鍵字");
    harness.send(Message::Search(SearchMessage::Pick {
        index: 0,
        background: false,
    }));
    assert!(harness.loaded().page.has_marks());
    send(&mut harness, FindMessage::Open);
    assert!(!harness.loaded().page.has_marks());
    send(&mut harness, FindMessage::Changed("第二".to_owned()));
    assert_eq!(
        harness.loaded().page.marked_terms(),
        Some(["第二".to_owned()].as_slice())
    );
    harness.send(Message::Escape);
    assert!(!harness.loaded().page.has_marks());
}

#[test]
fn the_bar_shows_the_count_and_its_buttons_send_messages() {
    let (_files, mut harness) = open("關鍵字。\n\n又一個關鍵字。\n");
    query(&mut harness, "關鍵字");
    let view = || Simulator::with_size(settings(), (1000.0, 700.0), harness.browser.view());
    assert!(view().find("第 1／2 處").is_ok());
    for (icon, message) in [
        (Icon::ArrowDown, FindMessage::Step { forward: true }),
        (Icon::ArrowUp, FindMessage::Step { forward: false }),
    ] {
        assert_eq!(click_icon(&harness.browser, icon), [Message::Find(message)]);
    }
}
