use super::harness::{Files, Harness};
use crate::browser::Message;
use crate::browser::tab::TabId;

fn ids(harness: &Harness) -> Vec<TabId> {
    harness.browser.tabs.iter().map(|tab| tab.id).collect()
}

fn three_tabs(files: &Files) -> Harness {
    let paths: Vec<_> = ["a.md", "b.md", "c.md"]
        .iter()
        .map(|name| files.write(name, &format!("# {name}\n")))
        .collect();
    Harness::new(&paths)
}

#[test]
fn pressing_a_tab_switches_to_it_and_cycling_wraps_around() {
    let files = Files::new();
    let mut harness = three_tabs(&files);
    let [a, b, c] = ids(&harness)[..] else {
        panic!("應有三個分頁")
    };
    harness.send(Message::TabPressed(b));
    harness.send(Message::DragEnded);
    assert_eq!(harness.browser.active, Some(b));
    assert_eq!(harness.browser.title(), "b.md — Voile Visitor");
    harness.send(Message::CycleTab { forward: true });
    assert_eq!(harness.browser.active, Some(c));
    harness.send(Message::CycleTab { forward: true });
    assert_eq!(harness.browser.active, Some(a));
    harness.send(Message::CycleTab { forward: false });
    assert_eq!(harness.browser.active, Some(c));
}

#[test]
fn closing_the_active_tab_activates_its_neighbour() {
    let files = Files::new();
    let mut harness = three_tabs(&files);
    let [a, b, c] = ids(&harness)[..] else {
        panic!("應有三個分頁")
    };
    harness.send(Message::TabPressed(b));
    harness.send(Message::CloseActiveTab);
    assert_eq!(ids(&harness), [a, c]);
    assert_eq!(harness.browser.active, Some(c));
    harness.send(Message::CloseTab(a));
    assert_eq!(harness.browser.active, Some(c));
    harness.send(Message::CloseTab(c));
    assert!(harness.browser.tabs.is_empty());
    assert_eq!(harness.browser.active, None);
    assert_eq!(harness.browser.title(), "Voile Visitor");
    assert_eq!(harness.browser.address, "");
}

#[test]
fn dragging_a_tab_over_others_reorders_until_release() {
    let files = Files::new();
    let mut harness = three_tabs(&files);
    let [a, b, c] = ids(&harness)[..] else {
        panic!("應有三個分頁")
    };
    harness.send(Message::TabPressed(a));
    harness.send(Message::TabHovered(b));
    assert_eq!(ids(&harness), [b, a, c]);
    harness.send(Message::TabHovered(c));
    assert_eq!(ids(&harness), [b, c, a]);
    harness.send(Message::TabHovered(a));
    harness.send(Message::DragEnded);
    harness.send(Message::TabHovered(b));
    assert_eq!(ids(&harness), [b, c, a]);
    assert_eq!(harness.browser.active, Some(a));
}

#[test]
fn dropped_and_chosen_files_open_in_new_active_tabs() {
    let files = Files::new();
    let mut harness = three_tabs(&files);
    let dropped = files.write("拖進來的 筆記.md", "# 拖放\n");
    harness.send(Message::FileDropped(dropped.clone()));
    assert_eq!(harness.browser.tabs.len(), 4);
    assert_eq!(harness.active_path(), dropped);
    let chosen = [files.write("d.md", "# d\n"), files.write("e.md", "# e\n")];
    harness.send(Message::FilesChosen(chosen.to_vec()));
    assert_eq!(harness.browser.tabs.len(), 6);
    assert_eq!(harness.active_path(), chosen[0]);
    harness.send(Message::FilesChosen(Vec::new()));
    assert_eq!(harness.browser.tabs.len(), 6);
}

#[test]
fn switching_tabs_keeps_each_tab_scroll_position() {
    let files = Files::new();
    let long = super::harness::long_document("長", &["一", "二"]);
    let paths = [files.write("a.md", &long), files.write("b.md", &long)];
    let mut harness = Harness::new(&paths);
    let [a, b] = ids(&harness)[..] else {
        panic!("應有兩個分頁")
    };
    harness.scroll_to(15);
    harness.send(Message::TabPressed(b));
    assert_eq!(harness.top_block().0, 0);
    harness.scroll_to(30);
    harness.send(Message::TabPressed(a));
    assert_eq!(harness.top_block().0, 15);
    harness.send(Message::TabPressed(b));
    assert_eq!(harness.top_block().0, 30);
}

#[test]
fn toggling_the_theme_applies_to_every_tab() {
    let files = Files::new();
    let mut harness = three_tabs(&files);
    harness.send(Message::ToggleTheme);
    assert_eq!(harness.view_theme(), crate::theme::theme(true));
    harness.send(Message::ToggleTheme);
    assert_eq!(harness.view_theme(), crate::theme::theme(false));
}
