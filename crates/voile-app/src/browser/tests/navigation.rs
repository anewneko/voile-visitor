use iced::keyboard::Modifiers;

use super::harness::{Files, Harness, long_document};
use crate::browser::Message;
use crate::browser::tab::Content;
use crate::render;

fn click(harness: &mut Harness, target: &str) {
    harness.send(Message::Page(render::Message::LinkClicked(
        target.to_owned(),
    )));
}

#[test]
fn command_line_paths_open_in_tabs_with_the_first_active() {
    let files = Files::new();
    let a = files.write("a.md", "# 甲\n");
    let b = files.write("b.md", "# 乙\n");
    let harness = Harness::new(&[a.clone(), b.clone()]);
    assert_eq!(harness.tab_paths(), [a.clone(), b]);
    assert_eq!(harness.active_path(), a);
    assert_eq!(harness.browser.title(), "a.md — Voile Visitor");
    assert_eq!(harness.browser.address, a.display().to_string());
}

#[test]
fn relative_links_with_spaces_and_chinese_open_the_target() {
    let files = Files::new();
    let start = files.write("書庫/start.md", "# 起點\n");
    let notes = files.write("書庫/子資料夾/我的 筆記.md", "# 筆記\n");
    let chinese = files.write("書庫/中文.md", "# 中文\n");
    for (link, expected) in [
        ("子資料夾/我的%20筆記.md", &notes),
        ("中文.md", &chinese),
        (
            "./子資料夾/%E6%88%91%E7%9A%84%20%E7%AD%86%E8%A8%98.md",
            &notes,
        ),
        ("<./中文.md>", &chinese),
        ("子資料夾/../子資料夾/我的 筆記.md", &notes),
    ] {
        let mut harness = Harness::new(std::slice::from_ref(&start));
        click(&mut harness, link);
        assert_eq!(&harness.active_path(), expected, "{link}");
        assert!(harness.active().content.loaded().is_some(), "{link}");
        harness.send(Message::Back);
        assert_eq!(harness.active_path(), start, "{link}");
    }
}

#[test]
fn back_and_forward_move_through_the_tab_history() {
    let files = Files::new();
    let a = files.write("a.md", "[到乙](b.md)\n");
    let b = files.write("b.md", "[到丙](c.md)\n");
    let c = files.write("c.md", "# 丙\n");
    let mut harness = Harness::new(std::slice::from_ref(&a));
    click(&mut harness, "b.md");
    click(&mut harness, "c.md");
    harness.send(Message::Back);
    assert_eq!(harness.active_path(), b);
    harness.send(Message::Back);
    assert_eq!(harness.active_path(), a);
    harness.send(Message::Back);
    assert_eq!(harness.active_path(), a);
    harness.send(Message::Forward);
    harness.send(Message::Forward);
    assert_eq!(harness.active_path(), c);
    harness.send(Message::Back);
    click(&mut harness, "a.md");
    assert!(!harness.active().history.can_go_forward());
}

#[test]
fn missing_targets_show_the_not_found_page() {
    let files = Files::new();
    let a = files.write("a.md", "# 甲\n");
    let mut harness = Harness::new(std::slice::from_ref(&a));
    click(&mut harness, "不存在.md#標題");
    assert!(harness.is_missing());
    assert_eq!(harness.active_path(), files.path("不存在.md"));
    harness.send(Message::Back);
    assert_eq!(harness.active_path(), a);
    let missing = Harness::new(&[files.path("沒有這個檔案.md")]);
    assert!(missing.is_missing());
}

#[test]
fn non_markdown_files_and_unsupported_links_are_not_opened() {
    let files = Files::new();
    let a = files.write("a.md", "# 甲\n");
    files.write("image.png", "not really a png");
    let mut harness = Harness::new(std::slice::from_ref(&a));
    click(&mut harness, "javascript:alert(1)");
    assert_eq!(harness.active_path(), a);
    assert!(harness.status().contains("不支援"), "{}", harness.status());
    click(&mut harness, "image.png");
    assert!(matches!(harness.active().content, Content::Failed(_)));
}

#[test]
fn web_links_are_handed_to_the_system_without_navigating() {
    let files = Files::new();
    let a = files.write("a.md", "# 甲\n");
    let mut harness = Harness::new(std::slice::from_ref(&a));
    let task = harness
        .browser
        .update(Message::Page(render::Message::LinkClicked(
            "https://example.com/".to_owned(),
        )));
    drop(task);
    assert_eq!(harness.active_path(), a);
    assert_eq!(harness.browser.tabs.len(), 1);
    assert!(harness.status().contains("https://example.com/"));
}

#[test]
fn anchors_scroll_to_headings_across_and_within_documents() {
    let files = Files::new();
    let a = files.write("a.md", &long_document("甲", &["中段標題", "安裝步驟"]));
    files.write(
        "b.md",
        &long_document("乙", &["目標 Heading！", "目標 Heading！"]),
    );
    let mut harness = Harness::new(&[a]);
    click(&mut harness, "b.md#目標-heading-1");
    let second = harness
        .active()
        .content
        .loaded()
        .and_then(|loaded| {
            loaded
                .document
                .blocks()
                .iter()
                .rposition(|block| block.heading_text() == Some("目標 Heading！"))
        })
        .expect("有第二個標題");
    assert_eq!(harness.top_block().0, second);
    harness.send(Message::Back);
    click(&mut harness, "#%E5%AE%89%E8%A3%9D%E6%AD%A5%E9%A9%9F");
    assert_eq!(harness.top_block().0, harness.heading_block("安裝步驟"));
    click(&mut harness, "#中段標題");
    assert_eq!(harness.top_block().0, harness.heading_block("中段標題"));
}

#[test]
fn same_document_links_keep_the_page_and_go_back_to_the_old_position() {
    let files = Files::new();
    let a = files.write("a.md", &long_document("甲", &["第一節", "第二節"]));
    let mut harness = Harness::new(std::slice::from_ref(&a));
    harness.scroll_to(5);
    let serial = harness.active().serial;
    click(&mut harness, "#第二節");
    assert_eq!(harness.active().serial, serial);
    assert_eq!(harness.active().history.entries().len(), 2);
    harness.send(Message::Back);
    assert_eq!(harness.top_block().0, 5);
    harness.send(Message::Forward);
    assert_eq!(harness.top_block().0, harness.heading_block("第二節"));
}

#[test]
fn missing_anchor_keeps_the_document_and_reports_it() {
    let files = Files::new();
    let a = files.write("a.md", "# 甲\n");
    files.write("b.md", "# 乙\n");
    let mut harness = Harness::new(&[a]);
    click(&mut harness, "b.md#沒有這個標題");
    assert!(harness.active().content.loaded().is_some());
    assert!(
        harness.status().contains("沒有這個標題"),
        "{}",
        harness.status()
    );
}

#[test]
fn back_restores_the_scroll_position_of_the_previous_page() {
    let files = Files::new();
    let a = files.write("a.md", &long_document("甲", &["一", "二"]));
    files.write("b.md", &long_document("乙", &["三"]));
    let mut harness = Harness::new(&[a]);
    harness.scroll_to(20);
    click(&mut harness, "b.md");
    assert_eq!(harness.top_block().0, 0);
    harness.send(Message::Back);
    assert_eq!(harness.top_block().0, 20);
}

#[test]
fn ctrl_click_and_middle_click_open_background_tabs_after_the_current_one() {
    let files = Files::new();
    let a = files.write("a.md", "# 甲\n");
    let b = files.write("b.md", "# 乙\n");
    let c = files.write("c.md", "# 丙\n");
    let z = files.write("z.md", "# 末\n");
    let mut harness = Harness::new(&[a.clone(), z.clone()]);
    harness.send(Message::ModifiersChanged(Modifiers::CTRL));
    click(&mut harness, "b.md");
    harness.send(Message::ModifiersChanged(Modifiers::empty()));
    assert_eq!(harness.active_path(), a);
    assert_eq!(harness.tab_paths(), [a.clone(), b.clone(), z.clone()]);
    harness.send(Message::MiddleClick(true));
    click(&mut harness, "c.md#丙");
    harness.send(Message::MiddleClick(false));
    assert_eq!(harness.active_path(), a);
    assert_eq!(harness.tab_paths(), [a.clone(), c, b, z]);
    click(&mut harness, "b.md");
    assert_eq!(harness.browser.tabs.len(), 4);
    assert_eq!(harness.active_path(), files.path("b.md"));
}

#[test]
fn address_bar_accepts_quoted_paths_and_anchors() {
    let files = Files::new();
    let a = files.write("a.md", &long_document("甲", &["目標"]));
    let b = files.write("子 資料夾/b.md", "# 乙\n");
    let mut harness = Harness::new(&[]);
    harness.send(Message::AddressChanged(format!("\"{}\"", a.display())));
    harness.send(Message::AddressSubmitted);
    assert_eq!(harness.active_path(), a);
    harness.send(Message::AddressChanged("子 資料夾/b.md".to_owned()));
    harness.send(Message::AddressSubmitted);
    assert_eq!(harness.active_path(), b);
    harness.send(Message::Back);
    harness.send(Message::AddressChanged("#目標".to_owned()));
    harness.send(Message::AddressSubmitted);
    assert_eq!(harness.top_block().0, harness.heading_block("目標"));
    assert_eq!(harness.browser.tabs.len(), 1);
}

#[test]
fn reload_reads_the_file_again_and_keeps_the_position() {
    let files = Files::new();
    let a = files.write("a.md", &long_document("甲", &["一"]));
    let mut harness = Harness::new(std::slice::from_ref(&a));
    harness.scroll_to(10);
    files.write(
        "a.md",
        &format!("新的第一段\n\n{}", long_document("甲", &["一"])),
    );
    harness.send(Message::Reload);
    let loaded = harness.active().content.loaded().expect("已載入");
    assert!(loaded.document.source().starts_with("新的第一段"));
    assert_eq!(harness.top_block().0, 10);
}
