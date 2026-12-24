use std::time::Duration;

use super::harness::{Files, Harness};
use crate::browser::Message;
use crate::i18n::saving::Draft;
use crate::render;

fn unsupported_link(target: &str) -> Message {
    Message::Page(render::Message::LinkClicked(target.to_owned()))
}

#[test]
fn status_messages_disappear_after_a_while() {
    let files = Files::new();
    let a = files.write("a.md", "# 甲\n");
    let mut harness = Harness::new(std::slice::from_ref(&a));
    harness.browser.status_timer.delay = Some(Duration::ZERO);
    harness.send(unsupported_link("javascript:void(0)"));
    assert_eq!(harness.status(), "");
}

#[test]
fn a_newer_message_is_not_cleared_by_the_older_timer() {
    let files = Files::new();
    let a = files.write("a.md", "# 甲\n");
    let mut harness = Harness::new(std::slice::from_ref(&a));
    harness.browser.status_timer.delay = Some(Duration::ZERO);
    let older = harness.browser.update(unsupported_link("javascript:1"));
    let newer = harness.browser.update(unsupported_link("javascript:2"));
    harness.drive(older);
    assert!(
        harness.status().contains("javascript:2"),
        "{}",
        harness.status()
    );
    harness.drive(newer);
    assert_eq!(harness.status(), "");
}

#[test]
fn messages_shown_at_startup_also_disappear() {
    let files = Files::new();
    let session = files.write("config/session.json", "不是 JSON");
    let mut harness = Harness::with_stores(&[], &files.path("config/drafts"), Some(&session));
    assert!(harness.status().contains("無法讀取"));
    harness.browser.status_timer.delay = Some(Duration::ZERO);
    harness.send(Message::ModifiersChanged(
        iced::keyboard::Modifiers::default(),
    ));
    assert_eq!(harness.status(), "");
}

#[test]
fn the_warning_before_losing_edits_stays() {
    let files = Files::new();
    let a = files.write("a.md", "# 甲\n");
    let mut harness = Harness::new(std::slice::from_ref(&a));
    harness.browser.status_timer.delay = Some(Duration::ZERO);
    harness.browser.exit_blocked = true;
    harness.browser.status = Some(
        Draft::ExitBlocked {
            problem: Draft::CannotWrite.into(),
        }
        .into(),
    );
    harness.send(Message::ModifiersChanged(
        iced::keyboard::Modifiers::default(),
    ));
    assert!(harness.status().contains("再關閉一次"));
}
