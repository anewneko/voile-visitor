use iced::keyboard::{Key, Modifiers};
use iced::{Event, Point, Settings, Size, mouse};
use iced_test::simulator::Simulator;

use super::harness::{Files, Harness, double_click_elapsed};
use crate::browser::Message;
use crate::browser::input::shortcut;
use crate::conflict::Prompt;
use crate::editor;
use crate::render::{self, DEFAULT_FONT, PieceKey, Selection, Spot};

const WINDOW: (f32, f32) = (1000.0, 700.0);

fn settings() -> Settings {
    Settings {
        default_font: DEFAULT_FONT,
        fonts: crate::render::bundled_fonts(),
        ..Settings::default()
    }
}

fn spot(block: usize, offset: usize) -> Spot {
    Spot {
        key: PieceKey { block, piece: 0 },
        offset,
    }
}

fn select_some(harness: &mut Harness) {
    harness.send(Message::Page(render::Message::Select(Some(Selection {
        anchor: spot(0, 0),
        focus: spot(0, 3),
    }))));
    assert!(harness.browser.selected_text().is_some());
}

fn page_mut(harness: &mut Harness) -> &mut render::Page {
    let id = harness.browser.active.expect("有目前分頁");
    let tab = harness
        .browser
        .tabs
        .iter_mut()
        .find(|tab| tab.id == id)
        .expect("找得到分頁");
    &mut tab.content.loaded_mut().expect("已載入").page
}

fn editing(harness: &Harness) -> bool {
    harness.loaded().editor.is_editing()
}

fn double_click(harness: &mut Harness, block: usize, dx: f32) {
    let id = harness
        .loaded()
        .page
        .container_id(block)
        .cloned()
        .expect("有區塊");
    let bounds = Simulator::with_size(settings(), WINDOW, harness.browser.view())
        .find(id)
        .expect("找得到區塊")
        .bounds();
    let at = Point::new(bounds.x + dx, bounds.y + 10.0);
    let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
    ui.point_at(at);
    let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
    let release = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
    let _ = ui.simulate([
        press.clone(),
        release.clone(),
        press,
        release,
        double_click_elapsed(),
    ]);
    let messages: Vec<Message> = ui.into_messages().collect();
    assert!(
        !messages
            .iter()
            .any(|message| matches!(message, Message::Editor(_))),
        "{messages:?}"
    );
    for message in messages {
        harness.send(message);
    }
}

#[test]
fn ctrl_a_asks_to_select_all_but_ctrl_shift_a_does_not() {
    let key = Key::Character("a".into());
    assert_eq!(
        shortcut(&key, Some('a'), Modifiers::CTRL),
        Some(Message::SelectAllKey)
    );
    assert_eq!(
        shortcut(&key, Some('a'), Modifiers::CTRL | Modifiers::SHIFT),
        None
    );
}

#[test]
fn ctrl_a_selects_the_whole_page_with_the_copy_rules() {
    let files = Files::new();
    let a = files.write(
        "a.md",
        "# 標題\n\n- 項目\n- [ ] 待辦\n\n---\n\n| 甲 | 乙 |\n|----|----|\n| 1 | 2 |\n",
    );
    let mut harness = Harness::new(std::slice::from_ref(&a));
    harness.send(Message::SelectAllKey);
    assert_eq!(
        harness.browser.selected_text().as_deref(),
        Some("標題\n項目\n待辦\n甲\t乙\n1\t2")
    );
}

#[test]
fn ctrl_a_leaves_the_editor_and_the_address_bar_alone() {
    let files = Files::new();
    let a = files.write("a.md", "第一段\n\n第二段\n");
    let mut harness = Harness::new(std::slice::from_ref(&a));
    let block = harness.loaded().document.blocks()[0].id();
    harness.send(Message::Editor(editor::Message::Open {
        block,
        at: Point::ORIGIN,
        size: Size::new(100.0, 20.0),
    }));
    harness.send(Message::SelectAllKey);
    assert!(editing(&harness));
    assert_eq!(harness.browser.selected_text(), None);

    harness.send(Message::Editor(editor::Message::Close));
    harness.send(Message::FocusAddress);
    harness.send(Message::SelectAllKey);
    assert_eq!(harness.browser.selected_text(), None);
}

#[test]
fn escape_clears_the_selection_before_the_search_marks() {
    let files = Files::new();
    let a = files.write("a.md", "第一段關鍵字\n");
    let mut harness = Harness::new(std::slice::from_ref(&a));
    page_mut(&mut harness).set_marks(&["關鍵字".to_owned()], None);
    select_some(&mut harness);

    harness.send(Message::Escape);
    assert_eq!(harness.browser.selected_text(), None);
    assert!(harness.loaded().page.has_marks());

    harness.send(Message::Escape);
    assert!(!harness.loaded().page.has_marks());
}

#[test]
fn escape_cancels_a_prompt_before_clearing_the_selection() {
    let files = Files::new();
    let a = files.write("a.md", "第一段文字\n");
    let mut harness = Harness::new(std::slice::from_ref(&a));
    select_some(&mut harness);
    let id = harness.browser.active.expect("有目前分頁");
    harness
        .browser
        .tabs
        .iter_mut()
        .find(|tab| tab.id == id)
        .and_then(|tab| tab.content.loaded_mut())
        .expect("已載入")
        .prompt = Some(Prompt::Close);

    harness.send(Message::Escape);
    assert!(harness.loaded().prompt.is_none());
    assert!(harness.browser.selected_text().is_some());

    harness.send(Message::Escape);
    assert_eq!(harness.browser.selected_text(), None);
}

#[test]
fn double_clicking_in_the_browser_selects_a_word_without_editing() {
    let files = Files::new();
    let a = files.write("a.md", "今天很開心，hello world\n\n第二段\n");
    let mut harness = Harness::new(std::slice::from_ref(&a));
    double_click(&mut harness, 0, 20.0);
    assert_eq!(
        harness.browser.selected_text().as_deref(),
        Some("今天很開心")
    );
    assert!(!editing(&harness));
}

#[test]
fn a_locked_tab_supports_double_click_ctrl_a_and_escape() {
    let files = Files::new();
    let a = files.write("a.md", "今天很開心，hello world\n\n第二段\n");
    let mut harness = Harness::new(std::slice::from_ref(&a));
    harness.send(Message::ToggleLock);
    harness.browser.status = None;
    double_click(&mut harness, 0, 20.0);
    assert_eq!(
        harness.browser.selected_text().as_deref(),
        Some("今天很開心")
    );
    harness.send(Message::SelectAllKey);
    assert_eq!(
        harness.browser.selected_text().as_deref(),
        Some("今天很開心，hello world\n第二段")
    );
    harness.send(Message::Escape);
    assert_eq!(harness.browser.selected_text(), None);
    assert!(harness.status().is_empty(), "{}", harness.status());
}
