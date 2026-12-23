use iced::keyboard::key::{Code, Named, Physical};
use iced::keyboard::{self, Key, Location, Modifiers};
use iced::widget::text_editor::{Action, Edit, Motion};
use iced::{Event, Point, Size, mouse};
use iced_test::simulator::Simulator;

use super::harness::{Files, Harness, double_click_elapsed};
use super::menu_keys::press;
use super::mode::{act, edit};
use super::search::settings;
use super::split::{block_bounds, button, click};
use super::split_focus::type_key;
use crate::browser::Message;
use crate::browser::menu::Entry;
use crate::browser::mode::Mode;
use crate::editor;
use crate::render::{self, PieceKey, Selection, Spot};

const SOURCE: &str =
    "開頭 **粗** 段落\n\n- 清單一\n- 清單二\n\n| 甲 | 乙 |\n|----|----|\n| 一 | 二 |\n";
const COMMANDS: [(&str, Code); 4] = [
    ("剪下", Code::KeyX),
    ("複製", Code::KeyC),
    ("貼上", Code::KeyV),
    ("全選", Code::KeyA),
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Whole,
    Block(usize),
}

const KINDS: [Kind; 4] = [Kind::Whole, Kind::Block(0), Kind::Block(1), Kind::Block(2)];

pub(super) fn open(files: &Files, source: &str, kind: Kind) -> Harness {
    let mut harness = Harness::new(&[files.write("a.md", source)]);
    enter(&mut harness, kind);
    harness
}

pub(super) fn enter(harness: &mut Harness, kind: Kind) {
    match kind {
        Kind::Whole => harness.send(Message::SetMode(Mode::Source)),
        Kind::Block(index) => {
            let block = harness.loaded().document.blocks()[index].id();
            let (at, size) = (Point::ORIGIN, Size::new(100.0, 20.0));
            edit(harness, editor::Message::Open { block, at, size });
            harness.interact(&[double_click_elapsed()], mouse::Cursor::Unavailable);
        }
    }
    act(harness, Action::Move(Motion::DocumentStart));
}

pub(super) fn select_next(harness: &mut Harness, count: usize) {
    for _ in 0..count {
        act(harness, Action::Select(Motion::Right));
    }
}

pub(super) fn right_click(harness: &mut Harness, kind: Kind) {
    let at = match kind {
        Kind::Whole => Point::new(600.0, 400.0),
        Kind::Block(index) => {
            let id = harness.active().id;
            block_bounds(harness, id, index).center()
        }
    };
    button(
        harness,
        at,
        mouse::Event::ButtonPressed(mouse::Button::Right),
    );
    assert!(harness.browser.organizer.context_open(), "{kind:?}");
}

pub(super) fn pick(harness: &mut Harness, label: &str) {
    let at = {
        let mut ui = Simulator::with_size(settings(), (1000.0, 700.0), harness.browser.view());
        ui.find(label).expect("選單有這一項").bounds().center()
    };
    click(harness, at);
}

pub(super) fn ctrl(harness: &mut Harness, code: Code) {
    let letter = match code {
        Code::KeyX => "x",
        Code::KeyC => "c",
        Code::KeyV => "v",
        _ => "a",
    };
    let pressed = Event::Keyboard(keyboard::Event::KeyPressed {
        key: Key::Character(letter.into()),
        modified_key: Key::Character(letter.into()),
        physical_key: Physical::Code(code),
        location: Location::Standard,
        modifiers: Modifiers::CTRL,
        text: None,
        repeat: false,
    });
    harness.interact(&[pressed], mouse::Cursor::Unavailable);
}

pub(super) fn text(harness: &Harness) -> &str {
    harness.loaded().document.source()
}

pub(super) fn entries(harness: &Harness) -> Vec<(String, bool)> {
    let (_, block) = harness.browser.organizer.context.expect("右鍵選單開著");
    harness
        .browser
        .context_entries(block)
        .into_iter()
        .filter_map(|entry| match entry {
            Entry::Item { label, action, .. } => Some((label, action.is_some())),
            Entry::Separator => None,
        })
        .collect()
}

pub(super) fn able(harness: &Harness) -> Vec<bool> {
    let entries = entries(harness);
    let labels = entries.iter().map(|(label, _)| label.as_str());
    assert!(
        labels.take(4).eq(COMMANDS.iter().map(|(label, _)| *label)),
        "{entries:?}"
    );
    entries[..4].iter().map(|(_, able)| *able).collect()
}

fn organizing(entries: &[(String, bool)]) -> bool {
    entries.iter().any(|(label, _)| label.contains("拆分"))
}

#[test]
fn every_item_does_exactly_what_its_shortcut_does() {
    for kind in KINDS {
        for (label, code) in COMMANDS {
            for select in [0, 3] {
                if select == 0 && ["剪下", "複製"].contains(&label) {
                    continue;
                }
                let files = Files::new();
                let run = |by_menu: bool| {
                    let mut harness = open(&files, SOURCE, kind);
                    harness.clipboard.0 = Some("貼一\n貼二".to_owned());
                    select_next(&mut harness, select);
                    if by_menu {
                        right_click(&mut harness, kind);
                        pick(&mut harness, label);
                        assert!(!harness.browser.organizer.context_open());
                    } else {
                        ctrl(&mut harness, code);
                    }
                    let ran = (
                        text(&harness).to_owned(),
                        harness.loaded().editor.editing(),
                        harness.clipboard.0.clone(),
                    );
                    type_key(&mut harness, "字");
                    (ran, text(&harness).to_owned())
                };
                let (menu, keys) = (run(true), run(false));
                assert_eq!(menu, keys, "{kind:?} {label} {select}");
                let ((after, _, _), typed) = menu;
                let changes = ["剪下", "貼上"].contains(&label);
                assert_eq!(after != SOURCE, changes, "{kind:?} {label}");
                assert_ne!(typed, after, "執行後可以接著打字：{kind:?} {label}");
            }
        }
    }
}

#[test]
fn cut_and_copy_take_the_original_text() {
    for (kind, taken) in KINDS.into_iter().zip(["開頭 ", "開頭 ", "- 清", "| 甲"]) {
        let files = Files::new();
        let mut harness = open(&files, SOURCE, kind);
        select_next(&mut harness, 3);
        right_click(&mut harness, kind);
        pick(&mut harness, "複製");
        assert_eq!(harness.clipboard.0.as_deref(), Some(taken));
        assert_eq!(text(&harness), SOURCE);
        harness.clipboard.0 = None;
        right_click(&mut harness, kind);
        pick(&mut harness, "剪下");
        assert_eq!(harness.clipboard.0.as_deref(), Some(taken));
        assert_eq!(text(&harness), SOURCE.replacen(taken, "", 1));
        edit(&mut harness, editor::Message::Undo);
        assert_eq!(text(&harness), SOURCE);
    }
}

#[test]
fn a_right_click_keeps_the_selection_and_the_cursor() {
    for kind in KINDS {
        let files = Files::new();
        let mut harness = open(&files, SOURCE, kind);
        for select in [0, 2] {
            select_next(&mut harness, select);
            let before = harness.loaded().editor.editing();
            right_click(&mut harness, kind);
            assert_eq!(able(&harness), [select > 0, select > 0, true, true]);
            assert_eq!(organizing(&entries(&harness)), kind != Kind::Whole);
            assert_eq!(harness.loaded().editor.editing(), before, "{kind:?}");
            press(&mut harness, Named::Escape);
            assert!(!harness.browser.organizer.context_open());
            assert_eq!(harness.loaded().editor.editing(), before, "{kind:?}");
        }
        type_key(&mut harness, "字");
        assert!(
            text(&harness).contains('字'),
            "關掉選單後焦點還在：{kind:?}"
        );
    }
}

#[test]
fn the_menu_key_opens_the_same_menu() {
    for kind in KINDS {
        let files = Files::new();
        let mut harness = open(&files, SOURCE, kind);
        select_next(&mut harness, 2);
        right_click(&mut harness, kind);
        let clicked = entries(&harness);
        press(&mut harness, Named::Escape);
        press(&mut harness, Named::ContextMenu);
        assert_eq!(entries(&harness), clicked, "{kind:?}");
        assert_eq!(harness.browser.highlight, Some(0));
        press(&mut harness, Named::Enter);
        assert_ne!(text(&harness), SOURCE, "Enter 執行「剪下」");
        assert!(harness.clipboard.0.is_some());
    }
}

#[test]
fn pasting_without_text_on_the_clipboard_does_nothing() {
    for kind in KINDS {
        for empty in [None, Some(String::new())] {
            let files = Files::new();
            let mut harness = open(&files, SOURCE, kind);
            harness.clipboard.0 = empty;
            select_next(&mut harness, 2);
            let before = harness.loaded().editor.editing();
            right_click(&mut harness, kind);
            pick(&mut harness, "貼上");
            assert_eq!(text(&harness), SOURCE);
            assert_eq!(harness.loaded().editor.editing(), before, "{kind:?}");
        }
    }
}

#[test]
fn an_empty_document_being_edited_can_be_pasted_into() {
    let files = Files::new();
    for whole in [false, true] {
        let mut harness = Harness::new(&[files.write("a.md", "")]);
        if whole {
            harness.send(Message::SetMode(Mode::Source));
        } else {
            edit(&mut harness, editor::Message::OpenEmpty);
        }
        harness.clipboard.0 = Some("# 貼上的\n".to_owned());
        let caret = harness.input_method_cursor().expect("編輯框有焦點");
        button(
            &mut harness,
            caret.center(),
            mouse::Event::ButtonPressed(mouse::Button::Right),
        );
        assert_eq!(able(&harness), [false, false, true, true]);
        pick(&mut harness, "貼上");
        assert_eq!(text(&harness), "# 貼上的\n");
    }
}

#[test]
fn other_blocks_keep_the_page_menu_while_one_is_edited() {
    let files = Files::new();
    let mut harness = open(&files, SOURCE, Kind::Block(1));
    select_next(&mut harness, 2);
    right_click(&mut harness, Kind::Block(0));
    let labels = entries(&harness);
    assert_eq!(labels[0], ("搬移這個段落…".to_owned(), false));
    assert_eq!(labels.len(), 4);
}

#[test]
fn a_scrolled_editor_is_still_found_under_the_mouse() {
    let files = Files::new();
    let source = format!("{}結尾\n", "段落\n\n".repeat(60));
    let mut harness = open(&files, &source, Kind::Block(40));
    harness.scroll_to(35);
    right_click(&mut harness, Kind::Block(40));
    assert_eq!(able(&harness), [false, false, true, true]);
    press(&mut harness, Named::Escape);
    right_click(&mut harness, Kind::Block(38));
    assert_eq!(entries(&harness).len(), 4);
}

#[test]
fn the_rendered_page_keeps_its_menu() {
    let files = Files::new();
    let mut harness = Harness::new(&[files.write("a.md", SOURCE)]);
    let organize = ["搬移這一節…", "拆分這份文件…", "把其他文件合併到這裡…"];
    right_click(&mut harness, Kind::Block(0));
    let labels = |harness: &Harness| -> Vec<String> {
        entries(harness)
            .into_iter()
            .map(|(label, _)| label)
            .collect()
    };
    let plain = [&["搬移這個段落…"][..], &organize].concat();
    assert_eq!(labels(&harness), plain);
    press(&mut harness, Named::Escape);
    let spot = |offset| Spot {
        key: PieceKey { block: 0, piece: 0 },
        offset,
    };
    harness.send(Message::Page(render::Message::Select(Some(Selection {
        anchor: spot(0),
        focus: spot("開頭".len()),
    }))));
    right_click(&mut harness, Kind::Block(0));
    let marks = ["複製", "在書庫搜尋選取的文字", "防窺", "粗體", "斜體"];
    let selected = [&marks[..], &["搬移選取的段落…"], &organize].concat();
    assert_eq!(labels(&harness), selected);
    pick(&mut harness, "複製");
    assert_eq!(harness.clipboard.0.as_deref(), Some("開頭"));
    assert_eq!(text(&harness), SOURCE);
}

#[test]
fn typing_replaces_everything_after_select_all() {
    for kind in KINDS {
        let files = Files::new();
        let mut harness = open(&files, SOURCE, kind);
        right_click(&mut harness, kind);
        pick(&mut harness, "全選");
        assert_eq!(text(&harness), SOURCE);
        let whole = harness.loaded().editor.editing().expect("編輯中").1;
        assert_eq!(harness.loaded().editor.selected_text(), Some(whole.clone()));
        act(&mut harness, Action::Edit(Edit::Insert('新')));
        assert_eq!(text(&harness), SOURCE.replacen(&whole, "新", 1));
    }
}
