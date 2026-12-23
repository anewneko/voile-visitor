use std::path::PathBuf;

use iced::Size;
use voile_core::session::SessionStore;

use super::harness::{Files, Harness, long_document};
use super::split::{focus, shown, split};
use crate::browser::Message;
use crate::browser::session::SessionMessage;
use crate::browser::split::{Half, SplitMessage};

struct Setup {
    files: Files,
    session: PathBuf,
}

impl Setup {
    fn new() -> Self {
        let files = Files::new();
        let session = files.path("config/session.json");
        Self { files, session }
    }

    fn open(&self, paths: &[PathBuf]) -> Harness {
        let drafts = self.files.path("config/drafts");
        Harness::with_stores(paths, &drafts, Some(&self.session))
    }

    fn document(&self, name: &str) -> PathBuf {
        self.files
            .write(name, &long_document(name, &["甲節", "乙節"]))
    }

    fn close(harness: &mut Harness) {
        harness.send(Message::CloseRequested);
    }

    fn split(&self) -> Harness {
        let mut harness = self.open(&[self.document("a.md"), self.document("b.md")]);
        harness.send(split(SplitMessage::Toggle));
        harness.send(split(SplitMessage::Resized(0.45)));
        harness.scroll_to(30);
        harness.send(split(SplitMessage::Switch));
        harness.scroll_to(12);
        harness
    }
}

fn tops(harness: &mut Harness) -> [usize; 2] {
    shown(harness)
        .expect("已分割")
        .map(|id| harness.layout_of(id).top_block().unwrap().0)
}

fn names(harness: &Harness) -> [String; 2] {
    shown(harness)
        .expect("已分割")
        .map(|id| harness.browser.tab(id).unwrap().title())
}

#[test]
fn reopening_restores_both_documents_their_places_and_the_width() {
    let setup = Setup::new();
    let mut first = setup.split();
    Setup::close(&mut first);
    drop(first);

    let mut second = setup.open(&[]);
    assert_eq!(names(&second), ["a.md", "b.md"]);
    assert_eq!(focus(&second), Some(Half::Left));
    assert!((second.browser.split.unwrap().ratio - 0.45).abs() < 0.001);
    assert_eq!(tops(&mut second), [12, 30]);

    second.send(Message::Session(SessionMessage::WindowResized(Size::new(
        1600.0, 1000.0,
    ))));
    assert_eq!(tops(&mut second), [12, 30]);
}

#[test]
fn ending_the_split_is_remembered_too() {
    let setup = Setup::new();
    let mut first = setup.split();
    first.send(split(SplitMessage::Toggle));
    Setup::close(&mut first);
    drop(first);

    let stored = SessionStore::new(setup.session.clone()).load().unwrap();
    assert_eq!(stored.unwrap().split, None);
    let mut second = setup.open(&[]);
    assert!(second.browser.split.is_none());
    assert_eq!(second.browser.tabs.len(), 2);
    assert_eq!(second.top_block().0, 12);
}

#[test]
fn a_file_given_on_the_command_line_lands_on_the_focused_side() {
    let setup = Setup::new();
    let mut first = setup.split();
    Setup::close(&mut first);
    drop(first);

    let mut second = setup.open(&[setup.document("c.md")]);
    assert_eq!(names(&second), ["c.md", "b.md"]);
    Setup::close(&mut second);
    drop(second);

    let third = setup.open(&[setup.files.path("b.md")]);
    assert_eq!(names(&third), ["c.md", "b.md"]);
    assert_eq!(focus(&third), Some(Half::Right));
}
