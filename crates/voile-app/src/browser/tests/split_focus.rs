use iced::advanced::widget::operation::{Focusable, Outcome, black_box};
use iced::advanced::widget::{Id, Operation};
use iced::keyboard::key::{Code, NativeCode, Physical};
use iced::keyboard::{self, Key, Location, Modifiers};
use iced::widget::{row, text_editor};
use iced::{Element, Event, Pixels, Point, Rectangle, Size, Task, mouse};
use iced_test::core::clipboard;
use iced_test::core::renderer::Headless;
use iced_test::futures::futures::executor::block_on;
use iced_test::runtime::user_interface::{Cache, UserInterface};

use super::harness::{Files, Harness};
use super::split::{block_bounds, button, click, focus, select_all, split, split_open};
use crate::browser::Message;
use crate::browser::split::{Half, SplitMessage};
use crate::browser::tab::TabId;
use crate::editor::{self, EDITOR_ID};
use crate::render::DEFAULT_FONT;

fn typed(text: &str) -> Event {
    Event::Keyboard(keyboard::Event::KeyPressed {
        key: Key::Character(text.into()),
        modified_key: Key::Character(text.into()),
        physical_key: Physical::Unidentified(NativeCode::Unidentified),
        location: Location::Standard,
        modifiers: Modifiers::empty(),
        text: Some(text.into()),
        repeat: false,
    })
}

pub(super) fn type_key(harness: &mut Harness, text: &str) {
    harness.interact(&[typed(text)], mouse::Cursor::Unavailable);
}

fn source(harness: &Harness, id: TabId) -> String {
    harness.loaded_of(id).document.source().to_owned()
}

fn middle(bounds: Rectangle) -> Point {
    Point::new(bounds.x + 30.0, bounds.center_y())
}

fn edit_both(harness: &mut Harness, left: TabId, right: TabId) {
    for id in [left, right] {
        let at = middle(block_bounds(harness, id, 1));
        click(harness, at);
        assert!(harness.loaded_of(id).editor.is_editing());
    }
}

#[derive(Default)]
struct Focused(Vec<Id>);

impl Operation<Vec<Id>> for Focused {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Vec<Id>>)) {
        operate(self);
    }

    fn focusable(&mut self, id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if state.is_focused() {
            self.0.extend(id.cloned());
        }
    }

    fn finish(&self) -> Outcome<Vec<Id>> {
        Outcome::Some(self.0.clone())
    }
}

#[test]
fn two_editors_sharing_an_id_would_both_take_the_keyboard() {
    let contents = [text_editor::Content::new(), text_editor::Content::new()];
    let editors = contents.each_ref().map(|content| {
        Element::from(
            text_editor(content)
                .id(EDITOR_ID)
                .on_action(|action| action),
        )
    });
    let mut renderer: iced::Renderer =
        block_on(iced::Renderer::new(DEFAULT_FONT, Pixels(16.0), None)).unwrap();
    let mut ui: UserInterface<'_, text_editor::Action, iced::Theme, _> = UserInterface::build(
        row(editors),
        Size::new(400.0, 100.0),
        Cache::new(),
        &mut renderer,
    );
    let mut focus = iced::advanced::widget::operation::focusable::focus::<()>(Id::new(EDITOR_ID));
    ui.operate(&renderer, &mut black_box(&mut focus));
    let mut actions = Vec::new();
    let _ = ui.update(
        &[typed("x")],
        mouse::Cursor::Unavailable,
        &mut renderer,
        &mut clipboard::Null,
        &mut actions,
    );
    assert_eq!(actions.len(), 2);
}

#[test]
fn typing_reaches_only_the_focused_side() {
    let files = Files::new();
    let (mut harness, left, right) = split_open(&files, &["a.md", "b.md"]);
    edit_both(&mut harness, left, right);
    assert_eq!(focus(&harness), Some(Half::Right));
    let (left_text, right_text) = (source(&harness, left), source(&harness, right));

    type_key(&mut harness, "x");
    assert_eq!(source(&harness, left), left_text);
    assert_eq!(source(&harness, right).len(), right_text.len() + 1);

    harness.send(split(SplitMessage::Switch));
    assert_eq!(focus(&harness), Some(Half::Left));
    type_key(&mut harness, "y");
    assert_eq!(source(&harness, left).len(), left_text.len() + 1);
    assert_eq!(source(&harness, right).len(), right_text.len() + 1);
    assert!(harness.loaded_of(right).editor.is_editing());
}

#[test]
fn a_right_click_on_the_other_side_takes_the_keyboard_away_from_the_first() {
    let files = Files::new();
    let (mut harness, left, right) = split_open(&files, &["a.md", "b.md"]);
    let at = middle(block_bounds(&mut harness, left, 1));
    click(&mut harness, at);
    let left_text = source(&harness, left);
    let at = middle(block_bounds(&mut harness, right, 3));
    button(
        &mut harness,
        at,
        mouse::Event::ButtonPressed(mouse::Button::Right),
    );
    assert_eq!(focus(&harness), Some(Half::Right));
    assert!(harness.browser.organizer.context_open());
    type_key(&mut harness, "x");
    assert_eq!(source(&harness, left), left_text);
    assert!(harness.loaded_of(left).editor.is_editing());
}

#[test]
fn pressing_the_other_side_keeps_both_selections() {
    let files = Files::new();
    let (mut harness, left, right) = split_open(&files, &["a.md", "b.md"]);
    select_all(&mut harness, left);
    select_all(&mut harness, right);
    for (id, half) in [(left, Half::Left), (right, Half::Right)] {
        let bounds = block_bounds(&mut harness, id, 1);
        button(
            &mut harness,
            middle(bounds),
            mouse::Event::ButtonPressed(mouse::Button::Left),
        );
        assert_eq!(focus(&harness), Some(half));
        assert!(harness.loaded_of(left).page.has_selection(), "{half:?}");
        assert!(harness.loaded_of(right).page.has_selection(), "{half:?}");
    }
}

#[test]
fn a_click_on_the_other_side_focuses_it_and_still_starts_editing() {
    let files = Files::new();
    let (mut harness, left, _) = split_open(&files, &["a.md", "b.md"]);
    let at = middle(block_bounds(&mut harness, left, 1));
    click(&mut harness, at);
    assert_eq!(focus(&harness), Some(Half::Left));
    assert_eq!(harness.active().id, left);
    assert!(harness.browser.address.ends_with("a.md"));
    assert!(harness.loaded_of(left).editor.is_editing());
}

#[test]
fn scrolling_the_other_side_does_not_move_the_focus() {
    let files = Files::new();
    let (mut harness, left, _) = split_open(&files, &["a.md", "b.md"]);
    let at = middle(block_bounds(&mut harness, left, 3));
    button(
        &mut harness,
        at,
        mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Lines { x: 0.0, y: -5.0 },
        },
    );
    assert!(harness.layout_of(left).scroll_y > 0.0);
    assert_eq!(focus(&harness), Some(Half::Right));
}

#[test]
fn a_late_click_opens_the_side_it_happened_on() {
    let files = Files::new();
    let (mut harness, left, right) = split_open(&files, &["a.md", "b.md"]);
    let block = harness.loaded_of(left).document.blocks()[1].id();
    let open = Message::Editor(editor::Message::Open {
        block,
        at: Point::ORIGIN,
        size: Size::new(100.0, 20.0),
    });
    harness.send(Message::On(left, Box::new(open)));
    assert_eq!(focus(&harness), Some(Half::Left));
    assert!(harness.loaded_of(left).editor.is_editing());
    assert!(!harness.loaded_of(right).editor.is_editing());
}

#[test]
fn focus_shortcuts_are_bound() {
    use crate::browser::input::to_message;
    let key = |key: Key, code: Code, modifiers: Modifiers| {
        let event = Event::Keyboard(keyboard::Event::KeyPressed {
            modified_key: key.clone(),
            key,
            physical_key: Physical::Code(code),
            location: Location::Standard,
            modifiers,
            text: None,
            repeat: false,
        });
        to_message(
            event,
            iced::event::Status::Ignored,
            iced::window::Id::unique(),
        )
    };
    let toggle = Some(Message::Shortcut(Box::new(split(SplitMessage::Toggle))));
    assert_eq!(
        key(
            Key::Character("\\".into()),
            Code::Backslash,
            Modifiers::CTRL
        ),
        toggle
    );
    assert_eq!(
        key(
            Key::Character("ㄟ".into()),
            Code::Backslash,
            Modifiers::CTRL
        ),
        toggle
    );
    assert_eq!(
        key(
            Key::Named(keyboard::key::Named::F6),
            Code::F6,
            Modifiers::empty()
        ),
        Some(Message::Shortcut(Box::new(split(SplitMessage::Switch))))
    );
}

#[test]
fn only_one_element_ever_holds_the_keyboard() {
    let files = Files::new();
    let (mut harness, left, right) = split_open(&files, &["a.md", "b.md"]);
    edit_both(&mut harness, left, right);
    for _ in 0..3 {
        harness.send(split(SplitMessage::Switch));
        let found = focused(&mut harness);
        assert_eq!(found, [Id::new(EDITOR_ID)]);
    }
}

fn focused(harness: &mut Harness) -> Vec<Id> {
    let found = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let task: Task<Vec<Id>> = iced::advanced::widget::operate(Focused::default());
    let sink = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = sink.clone();
    harness.drive(task.then(move |ids| {
        seen.lock().unwrap().extend(ids);
        Task::<Message>::none()
    }));
    found.borrow_mut().extend(sink.lock().unwrap().drain(..));
    found.take()
}

#[test]
fn messages_from_a_closed_side_are_dropped() {
    let files = Files::new();
    let (mut harness, left, _) = split_open(&files, &["a.md", "b.md"]);
    harness.send(Message::CloseTab(left));
    assert!(harness.browser.split.is_none());
    harness.send(Message::On(left, Box::new(Message::Reload)));
    assert_eq!(harness.browser.tabs.len(), 1);
}
