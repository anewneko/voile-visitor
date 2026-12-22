use std::fs;
use std::path::{Path, PathBuf};

use iced::{Point, Size, window};
use voile_core::session::{SessionStore, WindowState};

use super::harness::{Files, Harness, long_document};
use crate::browser::Message;
use crate::browser::session::{Resume, SessionMessage};
use crate::render;

struct Setup {
    files: Files,
    session: PathBuf,
    drafts: PathBuf,
}

impl Setup {
    fn new() -> Self {
        let files = Files::new();
        let session = files.path("config/session.json");
        let drafts = files.path("config/drafts");
        Self {
            files,
            session,
            drafts,
        }
    }

    fn open(&self, paths: &[PathBuf]) -> Harness {
        Harness::with_stores(paths, &self.drafts, Some(&self.session))
    }

    fn reopen(&self, mut previous: Harness) -> Harness {
        previous.send(Message::CloseRequested);
        drop(previous);
        self.open(&[])
    }

    fn store(&self) -> SessionStore {
        SessionStore::new(self.session.clone())
    }
}

fn click(harness: &mut Harness, target: &str) {
    harness.send(Message::Page(render::Message::LinkClicked(
        target.to_owned(),
    )));
}

fn histories(harness: &Harness) -> Vec<(Vec<PathBuf>, usize)> {
    harness
        .browser
        .tabs
        .iter()
        .map(|tab| {
            let paths = tab
                .history
                .entries()
                .iter()
                .map(|entry| entry.path.clone())
                .collect();
            (paths, tab.history.current_index())
        })
        .collect()
}

fn insert_at_start(path: &Path, text: &str) {
    let old = fs::read_to_string(path).unwrap();
    fs::write(path, format!("{text}{old}")).unwrap();
}

#[test]
fn tabs_order_active_tab_and_histories_come_back() {
    let setup = Setup::new();
    let a = setup.files.write("a.md", "# 甲\n\n[乙](b.md)\n");
    let b = setup.files.write("b.md", "# 乙\n\n[丙](c.md)\n");
    setup.files.write("c.md", "# 丙\n");
    let d = setup.files.write("d.md", "# 丁\n");
    let mut first = setup.open(&[a.clone(), d.clone()]);
    click(&mut first, "b.md");
    click(&mut first, "c.md");
    first.send(Message::Back);
    first.send(Message::CycleTab { forward: true });
    first.send(Message::TabPressed(first.browser.tabs[1].id));
    first.send(Message::TabHovered(first.browser.tabs[0].id));
    first.send(Message::DragEnded);
    assert_eq!(first.tab_paths(), [d.clone(), b.clone()]);
    assert_eq!(first.active_path(), d);
    let expected = histories(&first);

    let second = setup.reopen(first);
    assert_eq!(histories(&second), expected);
    assert_eq!(second.tab_paths(), [d.clone(), b]);
    assert_eq!(second.active_path(), d);
    assert!(second.browser.tabs[1].history.can_go_back());
    assert!(second.browser.tabs[1].history.can_go_forward());
}

#[test]
fn the_reading_position_of_every_tab_comes_back() {
    let setup = Setup::new();
    let a = setup
        .files
        .write("a.md", &long_document("甲", &["一", "二"]));
    let b = setup
        .files
        .write("b.md", &long_document("乙", &["三", "四"]));
    let mut first = setup.open(&[a.clone(), b.clone()]);
    let in_a = first.heading_block("二");
    first.scroll_to(in_a);
    first.send(Message::CycleTab { forward: true });
    let in_b = first.heading_block("三") + 2;
    first.scroll_to(in_b);

    let mut second = setup.reopen(first);
    assert_eq!(second.active_path(), b);
    assert_eq!(second.top_block().0, in_b);
    second.send(Message::CycleTab { forward: true });
    assert_eq!(second.active_path(), a);
    assert_eq!(second.top_block().0, in_a);
}

#[test]
fn files_changed_while_closed_still_open_near_the_old_spot() {
    let setup = Setup::new();
    let a = setup
        .files
        .write("a.md", &long_document("甲", &["一", "二"]));
    let mut first = setup.open(std::slice::from_ref(&a));
    let block = first.heading_block("二") + 3;
    first.scroll_to(block);
    close(first);

    insert_at_start(&a, "新加的段落一\n\n新加的段落二\n\n");
    let mut second = setup.open(&[]);
    assert_eq!(second.top_block().0, block + 2);

    close(second);
    let changed = fs::read_to_string(&a)
        .unwrap()
        .replace("後記 2：", "後記 2（改寫）：");
    fs::write(&a, changed).unwrap();
    let mut third = setup.open(&[]);
    assert_eq!(third.top_block().0, block + 2);
}

#[test]
fn state_is_written_while_running_so_a_crash_keeps_it() {
    let setup = Setup::new();
    let a = setup.files.write("a.md", "# 甲\n\n[乙](b.md)\n");
    let b = setup.files.write("b.md", "# 乙\n");
    let mut first = setup.open(std::slice::from_ref(&a));
    click(&mut first, "b.md");
    let written = setup.store().load().unwrap().unwrap();
    assert_eq!(written.tabs.len(), 1);
    assert_eq!(written.tabs[0].history.current().path, b);
    drop(first);

    let second = setup.open(&[]);
    assert_eq!(second.active_path(), b);
    assert!(second.active().history.can_go_back());
}

#[test]
fn missing_files_keep_their_tab_and_show_the_not_found_page() {
    let setup = Setup::new();
    let a = setup.files.write("a.md", "# 甲\n");
    let b = setup.files.write("b.md", "# 乙\n");
    close(setup.open(&[a.clone(), b.clone()]));
    fs::remove_file(&a).unwrap();

    let mut second = setup.open(&[]);
    assert_eq!(second.tab_paths(), [a.clone(), b]);
    assert_eq!(second.active_path(), a);
    assert!(second.is_missing());
    second.send(Message::CloseRequested);
    let kept = setup.store().load().unwrap().unwrap();
    assert_eq!(kept.tabs.len(), 2);
}

#[test]
fn corrupt_session_files_open_an_empty_window() {
    let setup = Setup::new();
    fs::create_dir_all(setup.session.parent().unwrap()).unwrap();
    for bytes in [
        &b"{\"version\": 1, \"tabs\": 3"[..],
        b"\xff\x00garbage",
        b"[]",
    ] {
        fs::write(&setup.session, bytes).unwrap();
        let harness = setup.open(&[]);
        assert!(harness.browser.tabs.is_empty());
        assert!(
            harness.status().starts_with("上次的瀏覽狀態無法讀取"),
            "{}",
            harness.status()
        );
    }
    let a = setup.files.write("a.md", "# 甲\n");
    let mut harness = setup.open(std::slice::from_ref(&a));
    harness.send(Message::Reload);
    assert_eq!(setup.store().load().unwrap().unwrap().tabs.len(), 1);
}

#[test]
fn the_dark_theme_comes_back_and_old_files_open_light() {
    let setup = Setup::new();
    let a = setup.files.write(
        "a.md", "# 甲
",
    );
    fs::create_dir_all(setup.session.parent().unwrap()).unwrap();
    fs::write(&setup.session, b"{\"version\": 1, \"tabs\": []}").unwrap();
    let mut first = setup.open(std::slice::from_ref(&a));
    assert!(!first.browser.dark);
    first.send(Message::ToggleTheme);
    let second = setup.reopen(first);
    assert!(second.browser.dark);
    assert_eq!(second.browser.theme(), crate::theme::theme(true));
    assert!(second.loaded().page.is_dark());
}

#[test]
fn the_block_being_edited_and_the_cursor_come_back() {
    let setup = Setup::new();
    let a = setup.files.write("a.md", "# 甲\n\n第一段\n\n第二段\n");
    let mut first = setup.open(std::slice::from_ref(&a));
    first.type_at_start(2, "改");
    let cursor = first.loaded().editor.cursor().unwrap();
    assert_eq!(&first.loaded().document.source()[cursor..], "第二段\n");

    let second = setup.reopen(first);
    let loaded = second.loaded();
    assert_eq!(loaded.document.source(), "# 甲\n\n第一段\n\n改第二段\n");
    assert!(second.active().is_modified());
    assert_eq!(loaded.editor.cursor(), Some(cursor));
    let (range, _, _) = loaded.editor.editing().unwrap();
    assert_eq!(
        &loaded.document.source()[range.start..range.end],
        "改第二段"
    );
}

#[test]
fn command_line_files_are_added_or_activated_after_restoring() {
    let setup = Setup::new();
    let a = setup.files.write("a.md", "# 甲\n");
    let b = setup.files.write("b.md", "# 乙\n");
    let c = setup.files.write("c.md", "# 丙\n");
    close(setup.open(&[a.clone(), b.clone()]));

    let again = setup.open(std::slice::from_ref(&b));
    assert_eq!(again.tab_paths(), [a.clone(), b.clone()]);
    assert_eq!(again.active_path(), b);
    close(again);

    let more = setup.open(std::slice::from_ref(&c));
    assert_eq!(more.tab_paths(), [a.clone(), b.clone(), c.clone()]);
    assert_eq!(more.active_path(), c);
    close(more);

    if cfg!(windows) {
        let upper = PathBuf::from(a.to_string_lossy().to_uppercase());
        let same = setup.open(std::slice::from_ref(&upper));
        assert_eq!(same.tab_paths(), [a.clone(), b, c]);
        assert_eq!(same.active_path(), a);
    }
}

fn close(mut harness: Harness) {
    harness.send(Message::CloseRequested);
}

#[test]
fn window_size_position_and_maximized_state_come_back() {
    let setup = Setup::new();
    let mut first = setup.open(&[]);
    let session = |message| Message::Session(message);
    first.send(session(SessionMessage::WindowResized(Size::new(
        900.0, 640.0,
    ))));
    first.send(session(SessionMessage::WindowMoved(Point::new(
        120.0, 80.0,
    ))));
    first.send(session(SessionMessage::WindowQueried(Some((false, None)))));
    first.send(session(SessionMessage::WindowResized(Size::new(
        1920.0, 1040.0,
    ))));
    first.send(session(SessionMessage::WindowMoved(Point::new(-8.0, -8.0))));
    first.send(session(SessionMessage::WindowQueried(Some((
        true,
        Some(Point::new(-8.0, -8.0)),
    )))));
    first.send(Message::CloseRequested);
    assert_eq!(
        setup.store().load().unwrap().unwrap().window,
        Some(WindowState {
            width: 900.0,
            height: 640.0,
            position: Some((120.0, 80.0)),
            maximized: true,
        })
    );

    let settings = Resume::load(Some(setup.store())).window_settings();
    assert_eq!(settings.size, Size::new(900.0, 640.0));
    assert!(matches!(
        settings.position,
        window::Position::Specific(at) if at == Point::new(120.0, 80.0)
    ));
    assert!(settings.maximized);
    assert!(!settings.exit_on_close_request);
}

#[test]
fn without_a_session_the_window_uses_the_defaults() {
    let settings = Resume::load(None).window_settings();
    assert_eq!(settings.size, Size::new(1100.0, 850.0));
    assert!(matches!(settings.position, window::Position::Default));
    assert!(!settings.maximized);
}

#[test]
fn closing_every_tab_is_remembered_too() {
    let setup = Setup::new();
    let a = setup.files.write("a.md", "# 甲\n");
    let mut first = setup.open(std::slice::from_ref(&a));
    first.send(Message::CloseActiveTab);
    let second = setup.reopen(first);
    assert!(second.browser.tabs.is_empty());
}

#[test]
fn the_queried_position_counts_even_without_a_move_event() {
    let setup = Setup::new();
    let mut harness = setup.open(&[]);
    harness.send(Message::Session(SessionMessage::WindowResized(Size::new(
        800.0, 600.0,
    ))));
    harness.send(Message::Session(SessionMessage::WindowQueried(Some((
        false,
        Some(Point::new(30.0, 40.0)),
    )))));
    let window = setup.store().load().unwrap().unwrap().window.unwrap();
    assert_eq!(window.position, Some((30.0, 40.0)));
    assert_eq!((window.width, window.height), (800.0, 600.0));
}

#[test]
fn startup_resizes_keep_the_restored_position_until_the_user_acts() {
    let setup = Setup::new();
    let a = setup
        .files
        .write("a.md", &long_document("甲", &["一", "二"]));
    let mut first = setup.open(std::slice::from_ref(&a));
    let block = first.heading_block("二");
    first.scroll_to(block);

    let mut second = setup.reopen(first);
    assert!(second.browser.session.pinned.is_some());
    second.send(Message::Session(SessionMessage::WindowResized(Size::new(
        1600.0, 1000.0,
    ))));
    assert_eq!(second.top_block().0, block);
    let kept = setup.store().load().unwrap().unwrap();
    assert_eq!(kept.tabs[0].view.as_ref().unwrap().place.block, block);

    second.send(Message::Session(SessionMessage::Activity));
    assert!(second.browser.session.pinned.is_none());
    second.scroll_to(1);
    second.send(Message::Session(SessionMessage::Activity));
    let moved = setup.store().load().unwrap().unwrap();
    assert_eq!(moved.tabs[0].view.as_ref().unwrap().place.block, 1);
}

#[test]
fn wheel_ticks_are_listened_to_only_until_a_write_is_pending() {
    let setup = Setup::new();
    let a = setup.files.write(
        "a.md", "# 甲
",
    );
    let mut harness = setup.open(std::slice::from_ref(&a));
    harness.send(Message::Session(SessionMessage::Activity));
    assert!(harness.browser.session.pinned.is_none());
    assert!(harness.browser.session.wants_activity());
    let task = harness.browser.update(Message::ToggleTheme);
    assert!(!harness.browser.session.wants_activity());
    harness.drive(task);
    assert!(harness.browser.session.wants_activity());
}
