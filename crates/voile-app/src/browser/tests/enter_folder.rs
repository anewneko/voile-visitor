use iced::keyboard::key::Named;
use iced::keyboard::{Key, Modifiers};
use iced::widget::operation;

use super::completion::{center, click, harness, is_open, key, press, shelf, shows, tab, write};
use super::harness::Harness;
use crate::browser::{Browser, Message};

fn enter(harness: &mut Harness) -> String {
    press(harness, Named::Enter, Modifiers::empty());
    harness.browser.address.clone()
}

#[test]
fn enter_on_a_chosen_folder_lists_what_is_inside() {
    let files = shelf();
    let mut harness = harness(&files);
    write(&mut harness, "do");
    assert_eq!(tab(&mut harness), r"docs\");
    assert_eq!(enter(&mut harness), r"docs\");
    assert!(is_open(&harness));
    assert!(shows(&harness, r"deep\"));
    assert!(shows(&harness, "inner.md"));
    assert!(!shows(&harness, r"downloads\"));
    assert_eq!(harness.active_path(), files.path("books/now.md"));
    assert_eq!(harness.browser.tabs.len(), 1);

    press(&mut harness, Named::ArrowDown, Modifiers::empty());
    assert_eq!(harness.browser.address, r"docs\deep\");
    assert_eq!(enter(&mut harness), r"docs\deep\");
    assert!(shows(&harness, "end.md"));
    press(&mut harness, Named::ArrowDown, Modifiers::empty());
    assert_eq!(harness.browser.address, r"docs\deep\end.md");
    enter(&mut harness);
    assert!(!is_open(&harness));
    assert_eq!(harness.active_path(), files.path("books/docs/deep/end.md"));
}

#[test]
fn enter_again_stays_in_the_folder_until_something_is_chosen() {
    let files = shelf();
    let mut harness = harness(&files);
    write(&mut harness, "downloads");
    assert_eq!(enter(&mut harness), r"downloads\");
    assert_eq!(enter(&mut harness), r"downloads\");
    assert_eq!(harness.active_path(), files.path("books/now.md"));
    press(&mut harness, Named::ArrowUp, Modifiers::empty());
    assert_eq!(harness.browser.address, r"downloads\x.md");
}

#[test]
fn tab_chooses_a_lone_folder_before_entering_it() {
    let files = shelf();
    files.write("books/outer/only/a.md", "# 甲\n");
    let mut harness = harness(&files);
    write(&mut harness, "outer");
    assert_eq!(enter(&mut harness), r"outer\");
    assert_eq!(tab(&mut harness), r"outer\only\");
    assert_eq!(tab(&mut harness), r"outer\only\a.md");
}

#[test]
fn typed_folders_are_listed_with_or_without_a_separator() {
    let files = shelf();
    let mut harness = harness(&files);
    let absolute = files.path("books/docs").display().to_string();
    for (typed, entered) in [
        ("docs", r"docs\".to_owned()),
        ("../books/docs/", "../books/docs/".to_owned()),
        (absolute.as_str(), format!(r"{absolute}\")),
        (&format!("\"{absolute}\""), format!(r"{absolute}\")),
    ] {
        write(&mut harness, typed);
        assert_eq!(enter(&mut harness), entered);
        assert!(shows(&harness, "inner.md"), "{typed}");
        assert_eq!(harness.active_path(), files.path("books/now.md"));
    }
}

#[test]
fn a_clicked_folder_is_entered_and_typing_goes_on_after_it() {
    let files = shelf();
    let mut harness = harness(&files);
    write(&mut harness, "do");
    tab(&mut harness);
    let at = center(&harness, r"downloads\");
    click(&mut harness, at);
    assert_eq!(enter(&mut harness), r"downloads\");
    assert!(shows(&harness, "x.md"));
    let typed = key(Key::Character("x".into()), Some("x"), Modifiers::empty());
    harness.interact(&[typed], iced::mouse::Cursor::Unavailable);
    assert_eq!(harness.browser.address, r"downloads\x");
    assert_eq!(tab(&mut harness), r"downloads\x.md");
}

#[test]
fn a_new_tab_stays_blank_while_folders_are_entered() {
    let files = shelf();
    let mut harness = harness(&files);
    harness.send(Message::NewTab);
    harness.drive(operation::focus(Browser::address_id()));
    let folder = files.path("books/downloads").display().to_string();
    write(&mut harness, &folder);
    assert_eq!(enter(&mut harness), format!(r"{folder}\"));
    assert!(is_open(&harness));
    assert_eq!(harness.browser.tabs.len(), 2);
    tab(&mut harness);
    enter(&mut harness);
    assert_eq!(harness.browser.tabs.len(), 2);
    assert_eq!(harness.active_path(), files.path("books/downloads/x.md"));
}
