use std::fs;
use std::path::PathBuf;

use iced::advanced::input_method;
use iced::keyboard::Modifiers;
use iced::keyboard::key::Named;
use iced::widget::{Id, operation, text_editor};
use iced::{Event, mouse};

use super::completion::{press, tab};
use super::harness::{Files, Harness};
use super::split::{split, split_open};
use crate::browser::Message;
use crate::browser::find::FindMessage;
use crate::browser::mode::Mode;
use crate::browser::split::SplitMessage;
use crate::editor::{self, EDITOR_ID};

const SOURCE: &str = "# 標題\n\n段落\n\n- 清單\n";
const BLOCKS: [(&str, usize); 3] = [("標題", 0), ("段落", 1), ("清單", 2)];

fn esc(harness: &mut Harness) {
    press(harness, Named::Escape, Modifiers::empty());
}

fn opened(files: &Files) -> (Harness, PathBuf) {
    let path = files.write("a.md", SOURCE);
    (Harness::new(std::slice::from_ref(&path)), path)
}

fn focus_editor(harness: &mut Harness) {
    harness.drive(operation::focus(Id::new(EDITOR_ID)));
}

fn edit(harness: &mut Harness, block: usize) {
    harness.type_at_start(block, "");
    focus_editor(harness);
}

fn editing(harness: &Harness) -> bool {
    harness.loaded().editor.is_editing()
}

fn find_open(harness: &Harness) -> bool {
    harness.active().find.open
}

fn marked(harness: &Harness) -> bool {
    harness.loaded().page.marked_terms().is_some()
}

fn mark(harness: &mut Harness) {
    let tab = harness.browser.active_tab_mut().expect("有分頁");
    let loaded = tab.content.loaded_mut().expect("已載入");
    loaded.page.set_marks(&["段".to_owned()], None);
}

fn edit_with_find_bar(harness: &mut Harness, block: usize) {
    harness.type_at_start(block, "x");
    harness.send(Message::Editor(editor::Message::Close));
    harness.send(Message::Find(FindMessage::Open));
    harness.send(Message::Find(FindMessage::Changed("段".to_owned())));
    harness.send(Message::Editor(editor::Message::Undo));
    focus_editor(harness);
    assert!(editing(harness) && find_open(harness));
}

#[test]
fn escape_in_an_editor_keeps_the_find_bar_for_the_next_press() {
    for (name, block) in BLOCKS {
        let files = Files::new();
        let (mut harness, _) = opened(&files);
        edit_with_find_bar(&mut harness, block);
        esc(&mut harness);
        assert!(!editing(&harness), "{name}");
        assert!(find_open(&harness) && marked(&harness), "{name}");
        esc(&mut harness);
        assert!(!find_open(&harness), "{name}");
    }
}

#[test]
fn escape_in_an_editor_keeps_the_search_marks_for_the_next_press() {
    for (name, block) in BLOCKS {
        let files = Files::new();
        let (mut harness, _) = opened(&files);
        edit(&mut harness, block);
        mark(&mut harness);
        esc(&mut harness);
        assert!(!editing(&harness), "{name}");
        assert!(marked(&harness), "{name}");
        esc(&mut harness);
        assert!(!marked(&harness), "{name}");
    }
}

#[test]
fn escape_in_an_editor_keeps_the_question_card_for_the_next_press() {
    for (name, block) in BLOCKS {
        let files = Files::new();
        let (mut harness, path) = opened(&files);
        harness.type_at_start(block, "x");
        focus_editor(&mut harness);
        fs::write(&path, "外部修改\n").expect("可寫入");
        harness.send(Message::Save);
        assert!(harness.prompt().is_some(), "{name}");
        esc(&mut harness);
        assert!(!editing(&harness), "{name}");
        assert!(harness.prompt().is_some(), "{name}");
        esc(&mut harness);
        assert!(harness.prompt().is_none(), "{name}");
    }
}

#[test]
fn escape_from_each_side_of_a_split_only_handles_the_focused_one() {
    let files = Files::new();
    let (mut harness, left, right) = split_open(&files, &["a.md", "b.md"]);
    harness.send(split(SplitMessage::Switch));
    assert_eq!(harness.active().id, left);
    mark(&mut harness);
    harness.send(split(SplitMessage::Switch));
    edit(&mut harness, 0);
    mark(&mut harness);
    esc(&mut harness);
    assert!(!editing(&harness) && marked(&harness));
    esc(&mut harness);
    assert!(!marked(&harness));
    assert!(harness.loaded_of(left).page.marked_terms().is_some());

    harness.send(split(SplitMessage::Switch));
    assert_eq!(harness.active().id, left);
    edit(&mut harness, 0);
    mark(&mut harness);
    esc(&mut harness);
    assert!(!editing(&harness) && marked(&harness));
    esc(&mut harness);
    assert!(!marked(&harness));
    assert!(!harness.loaded_of(right).editor.is_editing());
}

#[test]
fn escape_in_the_find_bar_still_closes_it_and_keeps_the_next_layer() {
    let files = Files::new();
    let (mut harness, _) = opened(&files);
    harness.send(Message::Find(FindMessage::Open));
    harness.send(Message::Find(FindMessage::Changed("段".to_owned())));
    esc(&mut harness);
    assert!(!find_open(&harness) && !marked(&harness));
}

#[test]
fn escape_in_the_address_bar_still_closes_the_list_before_the_find_bar() {
    let files = Files::new();
    files.write("筆記一.md", "一\n");
    files.write("筆記二.md", "二\n");
    let (mut harness, _) = opened(&files);
    harness.send(Message::Find(FindMessage::Open));
    harness.send(Message::Find(FindMessage::Changed("段".to_owned())));
    harness.send(Message::FocusAddress);
    harness.send(Message::AddressChanged(
        files.path("筆記").display().to_string(),
    ));
    tab(&mut harness);
    assert!(harness.browser.completion.is_open());
    esc(&mut harness);
    assert!(!harness.browser.completion.is_open() && find_open(&harness));
    esc(&mut harness);
    assert!(!find_open(&harness));
}

#[test]
fn escape_in_source_mode_stays_there_and_handles_the_other_layers() {
    let files = Files::new();
    let (mut harness, path) = opened(&files);
    let id = harness.active().id;
    harness.send(Message::SetMode(Mode::Source));
    focus_editor(&mut harness);
    harness.send(Message::Editor(editor::Message::Action(
        text_editor::Action::Edit(text_editor::Edit::Insert('x')),
    )));
    fs::write(&path, "外部修改\n").expect("可寫入");
    harness.send(Message::Save);
    assert!(harness.prompt().is_some());
    mark(&mut harness);
    esc(&mut harness);
    assert!(harness.prompt().is_none());
    assert!(marked(&harness) && editing(&harness));
    esc(&mut harness);
    assert!(!marked(&harness) && editing(&harness));
    assert_eq!(harness.browser.tab(id).expect("有分頁").mode, Mode::Source);
}

#[test]
fn escape_during_a_composition_changes_nothing() {
    for (name, block) in BLOCKS {
        let files = Files::new();
        let (mut harness, _) = opened(&files);
        edit(&mut harness, block);
        mark(&mut harness);
        let ime = Event::InputMethod;
        let preedit = |text: &str| ime(input_method::Event::Preedit(text.to_owned(), None));
        harness.interact(
            &[ime(input_method::Event::Opened), preedit("ㄓㄨ")],
            mouse::Cursor::Unavailable,
        );
        esc(&mut harness);
        assert!(editing(&harness) && marked(&harness), "{name}");
        harness.interact(&[preedit("")], mouse::Cursor::Unavailable);
        esc(&mut harness);
        assert!(!editing(&harness) && marked(&harness), "{name}");
    }
}
