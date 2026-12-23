use super::harness::{Files, Harness};
use super::split::{focus, ids, opened, shown, split, split_open};
use crate::browser::Message;
use crate::browser::split::{Half, SplitMessage};
use crate::browser::tab_menu::{TabAction, TabMenuMessage};
use crate::render;

fn pick(id: crate::browser::tab::TabId, action: TabAction) -> Message {
    Message::TabMenu(TabMenuMessage::Pick(id, action))
}

fn three(files: &Files) -> (Harness, [crate::browser::tab::TabId; 3]) {
    let mut harness = opened(files, &["a.md", "b.md", "c.md"]);
    let ids: [_; 3] = ids(&harness).try_into().unwrap();
    harness.send(split(SplitMessage::Toggle));
    assert_eq!(shown(&harness), Some([ids[0], ids[1]]));
    (harness, ids)
}

#[test]
fn pressing_a_tab_replaces_the_focused_side() {
    let files = Files::new();
    let (mut harness, [a, b, c]) = three(&files);
    harness.send(Message::TabPressed(c));
    assert_eq!(shown(&harness), Some([a, c]));
    harness.send(split(SplitMessage::Switch));
    harness.send(Message::TabPressed(b));
    assert_eq!(shown(&harness), Some([b, c]));
}

#[test]
fn pressing_the_tab_on_the_other_side_only_moves_the_focus() {
    let files = Files::new();
    let (mut harness, [a, b, _]) = three(&files);
    harness.send(Message::TabPressed(a));
    assert_eq!(shown(&harness), Some([a, b]));
    assert_eq!(focus(&harness), Some(Half::Left));
}

#[test]
fn cycling_skips_the_tab_on_the_other_side() {
    let files = Files::new();
    let (mut harness, [a, b, c]) = three(&files);
    for (forward, right) in [(true, c), (true, b), (false, c), (false, b)] {
        harness.send(Message::CycleTab { forward });
        assert_eq!(shown(&harness), Some([a, right]));
    }
    harness.send(Message::CloseTab(c));
    harness.send(Message::CycleTab { forward: true });
    assert_eq!(shown(&harness), Some([a, b]));
}

#[test]
fn closing_either_shown_tab_leaves_the_other_one_in_place() {
    for close_focused in [true, false] {
        let files = Files::new();
        let (mut harness, left, right) = split_open(&files, &["a.md", "b.md", "c.md"]);
        harness.scroll_to(30);
        harness.send(split(SplitMessage::Switch));
        harness.scroll_to(12);
        let (closed, kept, top) = if close_focused {
            (left, right, 30)
        } else {
            (right, left, 12)
        };
        harness.send(Message::CloseTab(closed));
        assert!(harness.browser.split.is_none());
        assert_eq!(harness.active().id, kept);
        assert_eq!(harness.top_block().0, top);
        assert_eq!(harness.browser.tabs.len(), 2);
    }
}

#[test]
fn closing_background_tabs_keeps_the_split() {
    let files = Files::new();
    let (mut harness, [a, b, c]) = three(&files);
    harness.send(Message::CloseTab(c));
    assert_eq!(shown(&harness), Some([a, b]));
}

#[test]
fn closing_both_shown_tabs_ends_the_split() {
    let files = Files::new();
    let (mut harness, [a, b, c]) = three(&files);
    harness.send(Message::CloseTabs(vec![a, b]));
    assert!(harness.browser.split.is_none());
    assert_eq!(harness.active().id, c);

    let (mut harness, _) = three(&files);
    harness.send(Message::CloseTabs(ids(&harness)));
    assert!(harness.browser.split.is_none());
    assert!(harness.browser.active.is_none());
}

#[test]
fn the_tab_menu_puts_a_tab_beside_the_current_one() {
    let files = Files::new();
    let mut harness = opened(&files, &["a.md", "b.md", "c.md", "d.md"]);
    let [a, b, c, d] = ids(&harness)[..] else {
        panic!("四個分頁")
    };
    harness.send(pick(c, TabAction::Beside));
    assert_eq!(shown(&harness), Some([a, c]));
    assert_eq!(focus(&harness), Some(Half::Right));

    harness.send(pick(d, TabAction::Beside));
    assert_eq!(shown(&harness), Some([d, c]), "放到沒有焦點的那一邊");
    assert_eq!(focus(&harness), Some(Half::Right));

    harness.send(split(SplitMessage::Switch));
    harness.send(pick(b, TabAction::Beside));
    assert_eq!(shown(&harness), Some([d, b]));
    harness.send(pick(b, TabAction::Beside));
    assert_eq!(shown(&harness), Some([d, b]));
}

#[test]
fn a_document_already_on_the_other_side_takes_the_focus() {
    let files = Files::new();
    let (mut harness, [a, b, _]) = three(&files);
    let path = files.path("a.md");
    let task = harness
        .browser
        .open_at_anchor(&path, Some("甲節".to_owned()), false);
    harness.drive(task);
    assert_eq!(shown(&harness), Some([a, b]));
    assert_eq!(focus(&harness), Some(Half::Left));
    let heading = harness.heading_block("甲節");
    assert_eq!(harness.layout_of(a).top_block().unwrap().0, heading);
}

#[test]
fn a_link_opens_on_the_side_it_was_clicked() {
    let files = Files::new();
    let a = files.write("a.md", "[丙](c.md)\n");
    let b = files.write("b.md", "# 乙\n");
    let c = files.write("c.md", "# 丙\n");
    let mut harness = Harness::new(&[a, b.clone()]);
    harness.send(split(SplitMessage::Toggle));
    let [left, right] = shown(&harness).unwrap();
    let link = Message::Page(render::Message::LinkClicked("c.md".to_owned()));
    harness.send(Message::On(left, Box::new(link)));
    assert_eq!(shown(&harness), Some([left, right]));
    assert_eq!(harness.browser.tab(left).unwrap().path(), c);
    assert_eq!(harness.browser.tab(right).unwrap().path(), b);
    assert_eq!(focus(&harness), Some(Half::Left));
}

#[test]
fn a_new_tab_and_opened_files_land_on_the_focused_side() {
    let files = Files::new();
    let (mut harness, [a, _, _]) = three(&files);
    harness.send(Message::NewTab);
    let [left, right] = shown(&harness).unwrap();
    assert_eq!(left, a);
    assert!(harness.browser.tab(right).unwrap().is_blank());
    let path = files.write("e.md", "# 戊\n");
    harness.send(Message::FileDropped(path.clone()));
    let [left, right] = shown(&harness).unwrap();
    assert_eq!(left, a);
    assert_eq!(harness.browser.tab(right).unwrap().path(), path);
}
