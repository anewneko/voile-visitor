use std::fs;

use super::harness::{Files, Harness};
use super::language_visits::Visitor;
use super::links::in_library;
use super::marking::select_blocks;
use super::repair::right_click_link;
use super::source_menu::{Kind, open, right_click};
use crate::browser::Message;
use crate::browser::find::FindMessage;
use crate::browser::menu::MenuMessage;
use crate::browser::mode::Mode;
use crate::browser::settings::{Section, SettingsMessage};
use crate::browser::split::SplitMessage;
use crate::browser::tab_menu::{TabAction, TabMenuMessage};
use crate::browser::zoom::ZoomMessage;

fn unsaved(files: &Files) -> Harness {
    let path = files.write("draft.md", "# One\n");
    let drafts = files.path("drafts");
    let mut harness = Harness::with_drafts(&[path], &drafts);
    harness.type_at_start(0, "mine ");
    harness.send(Message::CloseRequested);
    drop(harness);
    Harness::with_drafts(&[], &drafts)
}

pub(super) fn visit_pages(files: &Files, visit: Visitor<'_>) {
    visit(&mut Harness::new(&[]), "welcome");
    visit(&mut unsaved(files), "welcome-drafts");
    fs::create_dir_all(files.path("folder")).unwrap();
    fs::write(files.path("binary.md"), [0xff, 0xfe, 0x00]).unwrap();
    for (path, name) in [
        ("none.md", "page-missing"),
        ("folder", "page-folder"),
        ("binary.md", "page-binary"),
    ] {
        visit(&mut Harness::new(&[files.path(path)]), name);
    }
    let path = files.write("a.md", "# One\n\ntwo two\n\nthree\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    visit(&mut harness, "page");
    harness.send(Message::Find(FindMessage::Open));
    harness.send(Message::Find(FindMessage::Changed("two".to_owned())));
    visit(&mut harness, "page-find");
    harness.send(Message::Find(FindMessage::Close));
    harness.send(Message::SetMode(Mode::Source));
    visit(&mut harness, "page-source");
}

pub(super) fn visit_settings(_files: &Files, visit: Visitor<'_>) {
    let mut harness = Harness::new(&[]);
    for (section, name) in [
        (Section::Appearance, "settings-appearance"),
        (Section::Images, "settings-images"),
        (Section::Keys, "settings-keys"),
        (Section::About, "settings-about"),
    ] {
        harness.send(Message::Settings(SettingsMessage::Open(section)));
        if section == Section::Images {
            for host in ["images.example.com", "a b"] {
                let typed = SettingsMessage::HostChanged(host.to_owned());
                harness.send(Message::Settings(typed));
                harness.send(Message::Settings(SettingsMessage::AddHost));
            }
            let measured = SettingsMessage::CacheMeasured(123_456_789);
            harness.send(Message::Settings(measured));
        }
        visit(&mut harness, name);
    }
}

pub(super) fn visit_menus(files: &Files, visit: Visitor<'_>) {
    let paths = ["a.md", "b.md"].map(|name| files.write(name, "# One\n\ntwo\n"));
    let mut harness = Harness::new(&paths);
    let id = harness.active().id;
    for state in ["", "-reversed"] {
        harness.send(Message::Menu(MenuMessage::Open));
        visit(&mut harness, &format!("menu-more{state}"));
        harness.send(Message::Menu(MenuMessage::Close));
        harness.send(Message::TabMenu(TabMenuMessage::Open(id)));
        visit(&mut harness, &format!("menu-tab{state}"));
        harness.send(Message::TabMenu(TabMenuMessage::Close));
        let bookmark = TabMenuMessage::Pick(id, TabAction::ToggleBookmark);
        harness.send(Message::TabMenu(bookmark));
        harness.send(Message::Split(SplitMessage::Toggle));
        harness.send(Message::Zoom(ZoomMessage::Larger));
        harness.send(Message::SetMode(Mode::Locked));
        harness.browser.status = None;
    }
    let mut editing = open(files, "one two\n\n# Three\n", Kind::Block(0));
    right_click(&mut editing, Kind::Block(0));
    visit(&mut editing, "menu-editor");
    let path = files.write("c.md", "**one**\n\n*two*\n\n>!six!<\n\nseven\n");
    let mut harness = Harness::new(&[path]);
    for block in 0..4 {
        select_blocks(&mut harness, (block, 0), (block, 3));
        right_click(&mut harness, Kind::Block(block));
        visit(&mut harness, &format!("menu-text-{block}"));
        harness.send(Message::Escape);
    }
    let broken = files.write("books/c.md", "[gone](none.md)\n");
    let mut harness = in_library(files, &[broken]);
    right_click_link(&mut harness, 0);
    visit(&mut harness, "menu-broken-link");
}
