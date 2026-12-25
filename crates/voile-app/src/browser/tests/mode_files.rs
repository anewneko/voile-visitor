use std::fs;
use std::path::{Path, PathBuf};

use iced::Point;
use iced::widget::text_editor::{Action, Edit, Motion};
use voile_core::diff::Side;
use voile_core::draft::{ContentHash, Draft};
use voile_core::link::HistoryEntry;

use super::harness::{Files, Harness};
use super::mode::{act, edit, insert, shown_source};
use super::split::{block_bounds, click, shown, split};
use super::split_focus::type_key;
use crate::browser::mode::Mode;
use crate::browser::split::SplitMessage;
use crate::browser::tab::TabId;
use crate::browser::watching::Event;
use crate::browser::{Go, Message};
use crate::conflict::{Choice, Prompt};
use crate::editor;
use crate::i18n::split::Split;

const MIXED: &str = "\u{feff}---\r\ntags: [a]\n---\r\n# 甲\r\n\n乙\n\r\n丙\r\n\r\n- [ ] 丁";
const THEIRS: &str =
    "\u{feff}---\r\ntags: [a]\n---\r\n# 甲\r\n\nAI 加的\r\n\r\n乙\n\r\n丙\r\n\r\n- [ ] 丁";

fn bytes(path: &Path) -> String {
    String::from_utf8(fs::read(path).expect("讀得到")).expect("是 UTF-8")
}

fn changed(harness: &mut Harness, path: &Path) {
    harness.send(Message::Watch(Event::Changed(vec![path.to_path_buf()])));
}

fn put_cursor_before(harness: &mut Harness, text: &str) {
    act(harness, Action::Move(Motion::DocumentStart));
    let source = shown_source(harness);
    let before = &source[..source.find(text).expect("找得到文字")];
    let breaks = editor::line_count(before) - 1;
    for _ in 0..breaks {
        act(harness, Action::Move(Motion::Down));
    }
}

fn source_tab(source: &str) -> (Files, PathBuf, Harness) {
    let files = Files::new();
    let path = files.write("a.md", source);
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.send(Message::SetMode(Mode::Source));
    (files, path, harness)
}

fn twins(source: &str) -> (Files, PathBuf, Harness, [TabId; 2]) {
    let files = Files::new();
    let path = files.write("a.md", source);
    let mut harness = Harness::new(std::slice::from_ref(&path));
    let _ = harness
        .browser
        .insert_tab(HistoryEntry::new(path.clone(), None));
    harness.send(split(SplitMessage::Toggle));
    let halves = shown(&harness).expect("已分割");
    (files, path, harness, halves)
}

fn text_of(harness: &Harness, id: TabId) -> &str {
    harness.loaded_of(id).document.source()
}

fn on(id: TabId, message: Message) -> Message {
    Message::On(id, Box::new(message))
}

#[test]
fn drafts_come_back_into_the_source_and_save_only_the_change() {
    let files = Files::new();
    let path = files.write("a.md", MIXED);
    let (drafts, session) = (files.path("drafts"), files.path("config/session.json"));
    let paths = std::slice::from_ref(&path);
    let mut first = Harness::with_stores(paths, &drafts, Some(&session));
    first.send(Message::SetMode(Mode::Source));
    put_cursor_before(&mut first, "丙");
    insert(&mut first, "未存的\n第二行");
    let typed = MIXED.replace('丙', "未存的\r\n第二行丙");
    assert_eq!(first.loaded().document.source(), typed);
    first.send(Message::CloseRequested);
    drop(first);
    assert_eq!(bytes(&path), MIXED);

    let mut second = Harness::with_stores(&[], &drafts, Some(&session));
    assert_eq!(second.active().mode, Mode::Source);
    assert_eq!(second.loaded().document.source(), typed);
    assert!(second.active().is_modified());
    act(&mut second, Action::Edit(Edit::Insert('、')));
    second.send(Message::Save);
    assert_eq!(bytes(&path), typed.replace("二行丙", "二行、丙"));
    assert_eq!(second.store().list().unwrap(), []);
}

#[test]
fn choosing_my_draft_shows_it_and_undo_does_not_reach_past_it() {
    let files = Files::new();
    let path = files.write("a.md", THEIRS);
    let mine = MIXED.replace('丁', "我的丁");
    let mut harness = Harness::new(&[]);
    let base = ContentHash::of(MIXED);
    let draft = Draft::new(path.clone(), base, mine.clone());
    harness.store().save(&draft).unwrap();
    harness.send(Message::FilesChosen(vec![path.clone()]));
    harness.send(Message::SetMode(Mode::Source));
    assert!(matches!(
        harness.prompt(),
        Some(Prompt::DraftConflict { .. })
    ));
    act(&mut harness, Action::Edit(Edit::Insert('壞')));
    assert_eq!(harness.loaded().document.source(), THEIRS);
    harness.choose(Choice::UseDraft);
    assert_eq!(harness.loaded().document.source(), mine);
    assert_eq!(format!("\u{feff}{}", shown_source(&harness)), mine);
    edit(&mut harness, editor::Message::Undo);
    assert_eq!(harness.loaded().document.source(), mine);
    act(&mut harness, Action::Move(Motion::DocumentEnd));
    act(&mut harness, Action::Edit(Edit::Insert('尾')));
    assert_eq!(bytes(&path), THEIRS);
    harness.send(Message::Save);
    assert_eq!(bytes(&path), format!("{mine}尾"));
}

#[test]
fn leaving_the_page_and_coming_back_keeps_unsaved_source() {
    let (files, path, mut harness) = source_tab(MIXED);
    let other = files.write("b.md", "# 別頁\n");
    put_cursor_before(&mut harness, "乙");
    insert(&mut harness, "改");
    let typed = MIXED.replace('乙', "改乙");
    harness.send(Message::Go(Go::Push(HistoryEntry::new(other, None))));
    assert_eq!(shown_source(&harness), "# 別頁\n");
    for go in [Go::Back, Go::Reload] {
        harness.send(Message::Go(go));
        assert_eq!(harness.loaded().document.source(), typed);
        assert_eq!(format!("\u{feff}{}", shown_source(&harness)), typed);
    }
    assert_eq!(bytes(&path), MIXED);
    harness.send(Message::Save);
    assert_eq!(bytes(&path), typed);
}

#[test]
fn an_unmodified_source_follows_the_file_and_keeps_the_cursor() {
    let (_files, path, mut harness) = source_tab(MIXED);
    put_cursor_before(&mut harness, "丙");
    fs::write(&path, THEIRS).unwrap();
    changed(&mut harness, &path);
    assert!(harness.loaded().editor.is_whole());
    assert_eq!(format!("\u{feff}{}", shown_source(&harness)), THEIRS);
    assert!(!harness.active().is_modified());
    let cursor = THEIRS.find('丙').expect("有丙");
    assert_eq!(harness.loaded().editor.cursor(), Some(cursor));
    edit(&mut harness, editor::Message::Undo);
    assert_eq!(harness.loaded().document.source(), THEIRS);
    act(&mut harness, Action::Edit(Edit::Insert('新')));
    harness.send(Message::Save);
    assert_eq!(bytes(&path), THEIRS.replace('丙', "新丙"));
}

fn conflicted() -> (Files, PathBuf, Harness, String) {
    let (files, path, mut harness) = source_tab(MIXED);
    put_cursor_before(&mut harness, "丙");
    insert(&mut harness, "我的");
    fs::write(&path, THEIRS).unwrap();
    changed(&mut harness, &path);
    assert_eq!(
        harness.prompt(),
        Some(Prompt::SaveConflict { closing: false })
    );
    act(&mut harness, Action::Edit(Edit::Insert('壞')));
    let mine = MIXED.replace('丙', "我的丙");
    assert_eq!(harness.loaded().document.source(), mine);
    assert_eq!(bytes(&path), THEIRS);
    (files, path, harness, mine)
}

#[test]
fn a_conflict_lets_me_keep_either_side_or_merge() {
    let (_files, path, mut harness, mine) = conflicted();
    harness.choose(Choice::KeepMine);
    assert_eq!(bytes(&path), mine);
    edit(&mut harness, editor::Message::Undo);
    harness.send(Message::Save);
    assert_eq!(bytes(&path), MIXED);

    let (_files, path, mut harness, _) = conflicted();
    harness.choose(Choice::TakeFile);
    assert_eq!(bytes(&path), THEIRS);
    assert_eq!(format!("\u{feff}{}", shown_source(&harness)), THEIRS);
    assert!(!harness.active().is_modified());

    let (_files, path, mut harness, _) = conflicted();
    harness.choose(Choice::Compare);
    let Some(Prompt::Compare(compare)) = harness.prompt() else {
        panic!("應該在比對");
    };
    let hunks = compare.merge.diff().hunks().count();
    assert_eq!(hunks, 2);
    harness.choose(Choice::Pick(0, Side::Theirs));
    harness.choose(Choice::Pick(1, Side::Mine));
    harness.choose(Choice::Apply);
    let merged = THEIRS.replace('丙', "我的丙");
    assert_eq!(harness.loaded().document.source(), merged);
    assert_eq!(format!("\u{feff}{}", shown_source(&harness)), merged);
    assert_eq!(bytes(&path), THEIRS);
    edit(&mut harness, editor::Message::Undo);
    assert_eq!(harness.loaded().document.source(), THEIRS);
    edit(&mut harness, editor::Message::Redo);
    harness.send(Message::Save);
    assert_eq!(bytes(&path), merged);
}

#[test]
fn a_file_that_vanishes_keeps_the_source_as_a_draft() {
    let (_files, path, mut harness) = source_tab(MIXED);
    put_cursor_before(&mut harness, "乙");
    insert(&mut harness, "改");
    fs::remove_file(&path).unwrap();
    changed(&mut harness, &path);
    assert!(harness.is_missing());
    fs::write(&path, MIXED).unwrap();
    changed(&mut harness, &path);
    let typed = MIXED.replace('乙', "改乙");
    assert_eq!(format!("\u{feff}{}", shown_source(&harness)), typed);
    harness.send(Message::Save);
    assert_eq!(bytes(&path), typed);
}

#[test]
fn a_source_beside_its_rendered_page_shares_one_file() {
    let (_files, path, mut harness, [left, right]) = twins(MIXED);
    harness.send(on(left, Message::SetMode(Mode::Source)));
    assert!(harness.loaded_of(left).editor.is_whole());
    assert!(!harness.loaded_of(right).editor.is_editing());
    put_cursor_before(&mut harness, "乙");
    insert(&mut harness, "左");
    let typed = MIXED.replace('乙', "左乙");

    let task = editor::Message::ToggleTask {
        block: harness
            .loaded_of(right)
            .document
            .blocks()
            .last()
            .expect("有清單")
            .id(),
        at: 3,
    };
    harness.send(on(right, Message::Editor(task.clone())));
    assert_eq!(harness.status(), Split::HeldByTwin.to_string());
    assert_eq!(text_of(&harness, right), MIXED);

    harness.send(on(left, Message::Save));
    assert_eq!(bytes(&path), typed);
    assert_eq!(text_of(&harness, right), typed);
    let block = harness
        .loaded_of(right)
        .document
        .blocks()
        .last()
        .expect("有清單")
        .id();
    let task = editor::Message::ToggleTask { block, at: 3 };
    harness.send(on(right, Message::Editor(task)));
    let checked = typed.replace("[ ]", "[x]");
    assert_eq!(text_of(&harness, right), checked);

    harness.send(on(left, Message::Editor(editor::Message::Undo)));
    assert_eq!(harness.status(), Split::HeldByTwin.to_string());
    assert_eq!(text_of(&harness, left), typed);
    harness.send(on(right, Message::Save));
    assert_eq!(bytes(&path), checked);
    assert_eq!(text_of(&harness, left), checked);
    let (_, source, _) = harness.loaded_of(left).editor.editing().expect("整份原文");
    assert_eq!(format!("\u{feff}{source}"), checked);
}

#[test]
fn two_sources_of_one_file_take_turns() {
    let (_files, path, mut harness, [left, right]) = twins(MIXED);
    let [near, far] = [left, right].map(|id| {
        let bounds = block_bounds(&mut harness, id, 1);
        Point::new(bounds.x + 2.0, bounds.y + 60.0)
    });
    let below = Point::new(far.x, far.y + 45.0);
    for id in [left, right] {
        harness.send(on(id, Message::SetMode(Mode::Source)));
    }
    click(&mut harness, near);
    type_key(&mut harness, "左");
    let typed = text_of(&harness, left).to_owned();
    assert_eq!(typed.replace('左', ""), MIXED);
    assert_ne!(typed, MIXED);
    assert_eq!(text_of(&harness, right), MIXED);

    click(&mut harness, far);
    type_key(&mut harness, "右");
    assert_eq!(harness.status(), Split::HeldByTwin.to_string());
    assert_eq!(text_of(&harness, right), MIXED);
    assert_eq!(text_of(&harness, left), typed);

    harness.send(on(left, Message::Save));
    assert_eq!(bytes(&path), typed);
    assert_eq!(text_of(&harness, right), typed);
    click(&mut harness, below);
    type_key(&mut harness, "右");
    let both = text_of(&harness, right).to_owned();
    assert_eq!(both.replace('右', ""), typed);
    assert_ne!(both, typed);
    harness.send(Message::Save);
    assert_eq!(bytes(&path), both);
    assert_eq!(text_of(&harness, left), both);
}
