use iced::{Point, mouse};

use super::harness::{Files, long_document};
use super::links::{in_library, poke};
use super::repair::{REPAIR, options, right_click_link};
use super::source_menu::pick;
use super::split::{block_bounds, button, ids, split};
use crate::browser::split::SplitMessage;

#[test]
fn the_link_is_found_on_a_scrolled_page() {
    let files = Files::new();
    let mut source = long_document("長文", &["甲節"]);
    source.push_str("\n[斷的](old.md)\n");
    source.push_str(&"\n結尾段落\n".repeat(40));
    let path = files.write("books/a.md", &source);
    let mut harness = in_library(&files, &[path]);
    let blocks = harness.loaded().document.blocks();
    let block = blocks
        .iter()
        .position(|block| source[block.range().to_range()].starts_with("[斷的]"))
        .unwrap();
    harness.scroll_to(block);
    assert!(harness.layout().scroll_y > 0.0);
    right_click_link(&mut harness, block);
    pick(&mut harness, REPAIR);
    assert_eq!(options(&harness).target.path, files.path("books/old.md"));
}

#[test]
fn a_right_click_on_the_other_side_of_a_split_uses_its_own_link() {
    let files = Files::new();
    let a = files.write("books/a.md", "[甲的](old-a.md)\n");
    let b = files.write("books/b.md", "[乙的](old-b.md)\n");
    let mut harness = in_library(&files, &[a, b]);
    harness.send(split(SplitMessage::Toggle));
    poke(&mut harness);
    for id in ids(&harness) {
        let bounds = block_bounds(&mut harness, id, 0);
        let at = Point::new(bounds.x + 6.0, bounds.y + 10.0);
        let press = mouse::Event::ButtonPressed(mouse::Button::Right);
        button(&mut harness, at, press);
        assert_eq!(harness.active().id, id);
        pick(&mut harness, REPAIR);
        let page = harness.active_path();
        let name = page.file_name().unwrap().to_string_lossy();
        let missing = files.path(&format!("books/old-{name}"));
        assert_eq!(options(&harness).target.path, missing);
        harness.send(crate::browser::Message::CloseDialog);
    }
}
