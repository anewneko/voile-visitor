use iced::Size;
use iced_test::simulator::Simulator;
use voile_core::language::Language;

use super::harness::{Files, Harness};
use super::language_screens::choose;
use super::language_visits::{
    Visitor, visit_bookmarks, visit_libraries, visit_outline, visit_search,
};
use super::language_visits_batch::{visit_batch, visit_replacing, visit_saving};
use super::language_visits_conflict::{visit_comparing, visit_pictures, visit_questions};
use super::language_visits_files::{
    visit_address, visit_creating, visit_deleting, visit_renaming, visit_sides, visit_tags,
};
use super::language_visits_links::{
    visit_backlinks, visit_broken, visit_moving, visit_repair, visit_repair_headings,
};
use super::language_visits_organize::{
    visit_merging, visit_moving_blocks, visit_refusals, visit_splitting,
};
use super::language_visits_window::{visit_menus, visit_pages, visit_settings};
use super::layout_audit::{Fault, Problem, problems};
use super::search::settings;
use super::split::{block_bounds, split_open};
use crate::browser::Message;
use crate::browser::find::{FindMessage, input_id};
use crate::browser::sidebar::SidebarMessage;

const NARROW: Size = Size::new(640.0, 560.0);

fn is_allowed(name: &str, problem: &Problem) -> bool {
    let sentence = problem.text.contains(['.', '。', '，', '：', ':']);
    let tight = name == "pictures-sides"
        || ["settings-", "compare"]
            .iter()
            .any(|at| name.starts_with(at));
    problem.fault == Fault::Folded && (sentence || tight)
}

fn assert_fits(walk: impl FnOnce(&Files, Visitor<'_>)) {
    let mut found = Vec::new();
    walk(&Files::new(), &mut |harness: &mut Harness, name| {
        let hidden = !harness.browser.sidebar.is_shown();
        if hidden {
            harness.send(Message::Sidebar(SidebarMessage::Toggle));
        }
        for language in Language::ALL {
            choose(harness, language);
            for problem in problems(harness, NARROW) {
                if !is_allowed(name, &problem) {
                    found.push(format!("{name} {}：{problem}", language.code()));
                }
            }
        }
        choose(harness, Language::TraditionalChinese);
        if hidden {
            harness.send(Message::Sidebar(SidebarMessage::Toggle));
        }
    });
    assert!(found.is_empty(), "{found:#?}");
}

macro_rules! fits {
    ($($name:ident: $($walk:ident),+;)+) => {
        $(
            #[test]
            fn $name() {
                $(assert_fits($walk);)+
            }
        )+
    };
}

fits! {
    libraries_fit_a_narrow_window: visit_libraries;
    outlines_and_bookmarks_fit_a_narrow_window: visit_outline, visit_bookmarks;
    searching_fits_a_narrow_window: visit_search, visit_address;
    file_dialogs_fit_a_narrow_window: visit_creating, visit_renaming, visit_deleting;
    tags_fit_a_narrow_window: visit_tags;
    side_by_side_fits_a_narrow_window: visit_sides;
    links_fit_a_narrow_window: visit_backlinks, visit_broken, visit_moving;
    repairs_fit_a_narrow_window: visit_repair, visit_repair_headings;
    batches_fit_a_narrow_window: visit_batch, visit_replacing;
    saving_fits_a_narrow_window: visit_saving, visit_questions;
    comparing_fits_a_narrow_window: visit_comparing;
    pictures_fit_a_narrow_window: visit_pictures;
    moving_blocks_fits_a_narrow_window: visit_moving_blocks, visit_refusals;
    splitting_and_merging_fit_a_narrow_window: visit_splitting, visit_merging;
    pages_fit_a_narrow_window: visit_pages;
    settings_fit_a_narrow_window: visit_settings;
    menus_fit_a_narrow_window: visit_menus;
}

#[test]
fn finding_beside_another_page_covers_nothing_and_keeps_the_place() {
    let files = Files::new();
    let (mut harness, _, _) = split_open(&files, &["a.md", "b.md"]);
    let id = harness.active().id;
    for block in [0, 5] {
        harness.scroll_to(block);
        let before = harness.layout_of(id).scroll_y;
        harness.send(Message::Find(FindMessage::Open));
        assert!((harness.layout_of(id).scroll_y - before).abs() < 1.0);
        if block == 0 {
            let title = block_bounds(&mut harness, id, 0);
            let mut ui = Simulator::with_size(settings(), (1000.0, 700.0), harness.browser.view());
            let find = ui.find(input_id()).expect("有搜尋列").bounds();
            assert!(find.y + find.height < title.y, "{find:?} {title:?}");
        }
        harness.send(Message::Find(FindMessage::Close));
        assert!((harness.layout_of(id).scroll_y - before).abs() < 1.0);
    }
}
