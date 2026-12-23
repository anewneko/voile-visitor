use iced::{Event, Point, Rectangle, mouse};
use iced_test::simulator::Simulator;

use super::harness::{Files, Harness, double_click_elapsed, long_document};
use super::search::settings;
use crate::browser::find::{FindMessage, input_id};
use crate::browser::sidebar::SidebarMessage;
use crate::browser::split::{Half, SplitMessage};
use crate::browser::tab::TabId;
use crate::browser::watching::Event as Watched;
use crate::browser::zoom::ZoomMessage;
use crate::browser::{Browser, Message};
use crate::conflict::Choice;
use crate::render::Selection;

const WINDOW: (f32, f32) = (1000.0, 700.0);
const DIVIDER_X: f32 = 500.0;

pub(super) fn split(message: SplitMessage) -> Message {
    Message::Split(message)
}

pub(super) fn ids(harness: &Harness) -> Vec<TabId> {
    harness.browser.tabs.iter().map(|tab| tab.id).collect()
}

pub(super) fn shown(harness: &Harness) -> Option<[TabId; 2]> {
    harness.browser.split_tabs()
}

pub(super) fn focus(harness: &Harness) -> Option<Half> {
    harness.browser.split.map(|split| split.focus)
}

pub(super) fn opened(files: &Files, names: &[&str]) -> Harness {
    let paths: Vec<_> = names
        .iter()
        .map(|name| files.write(name, &long_document(name, &["甲節", "乙節"])))
        .collect();
    Harness::new(&paths)
}

fn hide_sidebar(harness: &mut Harness) {
    harness.send(Message::Sidebar(SidebarMessage::Toggle));
    assert!(!harness.browser.sidebar.is_shown());
}

pub(super) fn split_open(files: &Files, names: &[&str]) -> (Harness, TabId, TabId) {
    let mut harness = opened(files, names);
    harness.send(split(SplitMessage::Toggle));
    let [left, right] = shown(&harness).expect("已分割");
    (harness, left, right)
}

fn page_bounds(harness: &Harness, id: TabId, index: usize) -> Rectangle {
    let block = harness.loaded_of(id).page.container_id(index).cloned();
    let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
    ui.find(block.expect("有區塊")).expect("找得到").bounds()
}

pub(super) fn block_bounds(harness: &mut Harness, id: TabId, index: usize) -> Rectangle {
    let scrolled = harness.layout_of(id).scroll_y;
    let bounds = page_bounds(harness, id, index);
    Rectangle {
        y: bounds.y - scrolled,
        ..bounds
    }
}

pub(super) fn button(harness: &mut Harness, at: Point, event: mouse::Event) {
    harness.interact(&[Event::Mouse(event)], mouse::Cursor::Available(at));
}

pub(super) fn click(harness: &mut Harness, at: Point) {
    let cursor = mouse::Cursor::Available(at);
    button(harness, at, mouse::Event::CursorMoved { position: at });
    button(
        harness,
        at,
        mouse::Event::ButtonPressed(mouse::Button::Left),
    );
    button(
        harness,
        at,
        mouse::Event::ButtonReleased(mouse::Button::Left),
    );
    harness.interact(&[double_click_elapsed()], cursor);
    harness.interact(&[double_click_elapsed()], cursor);
}

pub(super) fn select_all(harness: &mut Harness, id: TabId) -> Selection {
    let whole = harness.loaded_of(id).page.whole_selection().unwrap();
    let select = Message::Page(crate::render::Message::Select(Some(whole)));
    harness.send(Message::On(id, Box::new(select)));
    whole
}

fn has_text(browser: &Browser, wanted: &str) -> bool {
    let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
    ui.find(wanted).is_ok()
}

fn drag_divider(harness: &mut Harness, from: f32, to: f32) {
    let at = Point::new(from, 400.0);
    let end = Point::new(to, 400.0);
    button(
        harness,
        at,
        mouse::Event::ButtonPressed(mouse::Button::Left),
    );
    button(harness, end, mouse::Event::CursorMoved { position: end });
    button(
        harness,
        end,
        mouse::Event::ButtonReleased(mouse::Button::Left),
    );
}

#[test]
fn starting_shows_the_last_seen_tab_on_the_right_and_focuses_it() {
    let files = Files::new();
    let mut harness = opened(&files, &["a.md", "b.md", "c.md"]);
    let [a, _, c] = ids(&harness)[..] else {
        panic!("三個分頁")
    };
    harness.send(Message::TabPressed(c));
    harness.send(Message::TabPressed(a));
    harness.send(split(SplitMessage::Toggle));

    assert_eq!(shown(&harness), Some([a, c]));
    assert_eq!(focus(&harness), Some(Half::Right));
    assert_eq!(harness.active().id, c);
    assert!(harness.browser.address.ends_with("c.md"));
}

#[test]
fn without_a_last_seen_tab_a_neighbour_is_used() {
    let files = Files::new();
    let mut harness = opened(&files, &["a.md", "b.md"]);
    let [a, b] = ids(&harness)[..] else {
        panic!("兩個分頁")
    };
    harness.send(split(SplitMessage::Toggle));
    assert_eq!(shown(&harness), Some([a, b]));
}

#[test]
fn with_a_single_tab_the_right_side_is_a_new_tab() {
    let files = Files::new();
    let mut harness = opened(&files, &["a.md"]);
    harness.send(split(SplitMessage::Toggle));

    assert_eq!(harness.browser.tabs.len(), 2);
    assert!(harness.active().is_blank());
    assert_eq!(focus(&harness), Some(Half::Right));
}

#[test]
fn without_any_tab_nothing_happens() {
    let mut harness = Harness::new(&[]);
    harness.send(split(SplitMessage::Toggle));
    harness.send(split(SplitMessage::Switch));
    assert!(harness.browser.split.is_none());
    assert!(harness.browser.tabs.is_empty());
}

#[test]
fn ending_keeps_the_focused_document_and_both_tabs() {
    let files = Files::new();
    let (mut harness, left, right) = split_open(&files, &["a.md", "b.md"]);
    harness.send(split(SplitMessage::Toggle));
    assert!(harness.browser.split.is_none());
    assert_eq!(harness.active().id, right);
    assert_eq!(ids(&harness), [left, right]);

    harness.send(split(SplitMessage::Toggle));
    assert_eq!(shown(&harness), Some([right, left]));
}

#[test]
fn collapsing_a_side_leaves_the_other_one() {
    let files = Files::new();
    let (mut harness, left, right) = split_open(&files, &["a.md", "b.md"]);
    harness.send(split(SplitMessage::Collapse(right)));
    assert!(harness.browser.split.is_none());
    assert_eq!(harness.active().id, left);
    assert!(harness.browser.address.ends_with("a.md"));
    assert_eq!(harness.browser.tabs.len(), 2);
}

#[test]
fn each_side_is_labelled_only_while_split() {
    let files = Files::new();
    let mut harness = opened(&files, &["a.md", "b.md"]);
    let count = |harness: &Harness| {
        let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
        let found = ui.find("a.md").expect("分頁列有檔名").bounds();
        found.y
    };
    let tab_row = count(&harness);
    harness.send(split(SplitMessage::Toggle));
    assert_eq!(count(&harness), tab_row);
    let [left, right] = shown(&harness).unwrap();
    let top = page_bounds(&harness, left, 0).y;
    harness.send(split(SplitMessage::Toggle));
    assert!(
        page_bounds(&harness, right, 0).y < top,
        "沒分割時沒有標示列"
    );
    assert!(has_text(&harness.browser, "b.md"));
}

#[test]
fn both_sides_stay_in_place_when_the_width_changes() {
    let files = Files::new();
    let (mut harness, left, right) = split_open(&files, &["a.md", "b.md"]);
    harness.scroll_to(30);
    harness.send(split(SplitMessage::Switch));
    harness.scroll_to(12);

    for ratio in [0.4, 0.55] {
        harness.send(split(SplitMessage::Resized(ratio)));
        assert_eq!(harness.layout_of(left).top_block().unwrap().0, 12);
        assert_eq!(harness.layout_of(right).top_block().unwrap().0, 30);
    }
    harness.send(Message::Zoom(ZoomMessage::Larger));
    assert_eq!(harness.layout_of(left).top_block().unwrap().0, 12);
    assert_eq!(harness.layout_of(right).top_block().unwrap().0, 30);

    harness.send(split(SplitMessage::Toggle));
    assert_eq!(harness.active().id, left);
    assert_eq!(harness.top_block().0, 12);
    harness.send(split(SplitMessage::Toggle));
    assert_eq!(harness.layout_of(left).top_block().unwrap().0, 12);
    assert_eq!(harness.layout_of(right).top_block().unwrap().0, 30);
}

#[test]
fn dragging_the_divider_reflows_only_on_release() {
    let files = Files::new();
    let (mut harness, left, _) = split_open(&files, &["a.md", "b.md"]);
    hide_sidebar(&mut harness);
    let before = page_bounds(&harness, left, 0).width;
    let at = Point::new(DIVIDER_X, 400.0);
    let end = Point::new(400.0, 400.0);
    button(
        &mut harness,
        at,
        mouse::Event::ButtonPressed(mouse::Button::Left),
    );
    button(
        &mut harness,
        end,
        mouse::Event::CursorMoved { position: end },
    );
    assert!((page_bounds(&harness, left, 0).width - before).abs() < 0.5);
    button(
        &mut harness,
        end,
        mouse::Event::ButtonReleased(mouse::Button::Left),
    );
    assert!(page_bounds(&harness, left, 0).width < before - 50.0);
    assert_eq!(focus(&harness), Some(Half::Right), "拖曳分隔線不換焦點");
}

#[test]
fn everything_on_a_side_stays_inside_it() {
    let files = Files::new();
    let original = "# 甲\n\n段落\n";
    let path = files.write("a.md", original);
    let mut harness = Harness::new(&[path.clone(), files.write("b.md", "# 乙\n")]);
    harness.type_at_start(1, "我的");
    files.write("a.md", "# 甲\n\nAI 改的\n");
    harness.send(Message::Watch(Watched::Changed(vec![path])));
    harness.choose(Choice::Compare);
    harness.send(split(SplitMessage::Toggle));
    harness.send(Message::Find(FindMessage::Open));

    let [left, right] = shown(&harness).unwrap();
    let edge = page_bounds(&harness, right, 0).x;
    let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
    for action in ["全部採用右邊", "取消", "套用合併結果"] {
        let bounds = ui.find(action).expect("找得到").bounds();
        assert!(bounds.x + bounds.width < edge, "{action}：{bounds:?}");
        assert!(bounds.height < 30.0, "{action} 沒有擠成多行：{bounds:?}");
    }
    let find = ui.find(input_id()).expect("找得到搜尋列").bounds();
    assert!(find.x > edge - 40.0 && find.width > 60.0, "{find:?}");
    assert!(find.x + find.width < WINDOW.0);
    assert_ne!(left, right);
}

#[test]
fn each_side_keeps_a_minimum_width_and_a_double_click_evens_them() {
    let files = Files::new();
    let (mut harness, left, _) = split_open(&files, &["a.md", "b.md"]);
    hide_sidebar(&mut harness);
    let even = page_bounds(&harness, left, 0).width;
    drag_divider(&mut harness, DIVIDER_X, 20.0);
    let ratio = harness.browser.split.unwrap().ratio;
    assert!((ratio * 993.0 - 320.0).abs() < 1.0, "{ratio}");

    let at = Point::new(323.0, 400.0);
    for _ in 0..2 {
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
    }
    assert!((page_bounds(&harness, left, 0).width - even).abs() < 0.5);
}
