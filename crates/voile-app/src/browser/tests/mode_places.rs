use std::fs;

use iced::Point;
use iced::widget::text_editor::{Action, Edit, Motion};
use iced_test::simulator::Simulator;

use super::harness::{Files, Harness, long_document};
use super::mode::{act, edit, insert, shown_source};
use super::search::{settings, with_libraries};
use super::split_focus::type_key;
use super::tag_picker::shelf;
use super::tagging::{add, on_disk, tag};
use crate::browser::bookmarks::{BookmarkMessage, Pane};
use crate::browser::mode::Mode;
use crate::browser::organize::{OrganizeMessage, Start};
use crate::browser::outline::OutlineMessage;
use crate::browser::search::SearchMessage;
use crate::browser::tagging::TagMessage;
use crate::browser::{Browser, Go, Message};
use crate::editor;
use crate::render;

const FRONT: &str = "---\ntags: [a]\n---\n";

fn guide() -> String {
    format!(
        "{FRONT}{}",
        long_document("指南", &["安裝", "設定", "移除"])
    )
}

fn shows(browser: &Browser, label: &str) -> bool {
    let mut ui = Simulator::with_size(settings(), (1000.0, 700.0), browser.view());
    ui.find(label).is_ok()
}

fn is_at_heading(harness: &mut Harness, heading: &str) {
    let block = harness.heading_block(heading);
    let (top, within) = harness.top_block();
    assert_eq!(top, block, "{heading}");
    assert!(within.abs() < 3.0, "{heading}：{within}");
    let loaded = harness.loaded();
    assert_eq!(loaded.editor.cursor(), None, "到達不算點過或打過字");
    let start = loaded.document.blocks()[block].range().start;
    let (range, text, _) = loaded.editor.editing().expect("整份原文");
    assert_eq!(text, loaded.document.source()[range.to_range()]);
    act(harness, Action::Edit(Edit::Insert('新')));
    let typed = &harness.loaded().document.source()[start..];
    assert!(typed.starts_with(&format!("新## {heading}")), "{heading}");
    assert_eq!(harness.top_block().0, block, "打字後畫面不跳走");
    edit(harness, editor::Message::Undo);
}

#[test]
fn headings_reached_from_lists_and_links_take_the_cursor_along() {
    let files = Files::new();
    let path = files.write("books/guide.md", &guide());
    let mut harness = with_libraries(&files, std::slice::from_ref(&path), &["books"]);
    harness.send(Message::SetMode(Mode::Source));
    act(&mut harness, Action::Move(Motion::DocumentEnd));

    let link = render::Message::LinkClicked("#設定".to_owned());
    harness.send(Message::Page(link));
    is_at_heading(&mut harness, "設定");

    let outline = OutlineMessage::Pick {
        path: path.clone(),
        anchor: Some("安裝".to_owned()),
        background: false,
    };
    harness.send(Message::Outline(outline));
    is_at_heading(&mut harness, "安裝");

    harness.send(Message::Bookmarks(BookmarkMessage::Toggle));
    let bookmark = harness.browser.bookmarks.list.get(&path);
    assert_eq!(
        bookmark.and_then(|bookmark| bookmark.anchor.clone()),
        Some("安裝".to_owned())
    );
    act(&mut harness, Action::Move(Motion::DocumentEnd));
    harness.send(Message::Bookmarks(BookmarkMessage::Pick {
        pane: Pane::Bookmarks,
        path,
        background: false,
    }));
    is_at_heading(&mut harness, "安裝");
}

#[test]
fn a_search_hit_takes_the_cursor_to_its_block() {
    let files = Files::new();
    let source = guide().replace("後記 3：", "後記海苔：");
    let path = files.write("books/guide.md", &source);
    let mut harness = with_libraries(&files, std::slice::from_ref(&path), &["books"]);
    harness.send(Message::SetMode(Mode::Source));
    act(&mut harness, Action::Move(Motion::DocumentStart));
    harness.send(Message::AddressChanged("海苔".to_owned()));
    harness.send(Message::AddressSubmitted);
    harness.send(Message::Search(SearchMessage::Pick {
        index: 0,
        background: false,
    }));
    assert_eq!(harness.loaded().editor.cursor(), None);
    act(&mut harness, Action::Edit(Edit::Insert('新')));
    let expected = source.replace("後記海苔", "新後記海苔");
    assert_eq!(shown_source(&harness), expected);
}

#[test]
fn a_document_opened_at_a_heading_starts_there() {
    let files = Files::new();
    let guide = files.write("guide.md", &guide());
    let start = files.write("a.md", "[安裝](guide.md#移除)\n");
    let mut harness = Harness::new(std::slice::from_ref(&start));
    harness.send(Message::SetMode(Mode::Source));
    let link = render::Message::LinkClicked("guide.md#移除".to_owned());
    harness.send(Message::Page(link));
    assert_eq!(harness.active_path(), guide);
    assert_eq!(harness.active().mode, Mode::Source);
    is_at_heading(&mut harness, "移除");
    harness.send(Message::Go(Go::Back));
    assert_eq!(shown_source(&harness), "[安裝](guide.md#移除)\n");
}

#[test]
fn the_first_heading_is_reached_below_a_tall_frontmatter() {
    let files = Files::new();
    let front = format!("---\ntags: [a]\n{}---\n", "note: x\n".repeat(80));
    let source = format!("{front}{}", long_document("指南", &["安裝"]));
    let path = files.write("a.md", &source);
    let mut harness = Harness::new(&[path]);
    harness.send(Message::SetMode(Mode::Source));
    assert!(harness.layout().scroll_y < 40.0);
    harness.send(Message::Page(render::Message::LinkClicked(
        "#指南".to_owned(),
    )));
    let layout = harness.layout();
    assert!(
        layout.scroll_y + layout.viewport_height > 84.0 * 20.0,
        "{}",
        layout.scroll_y
    );
}

#[test]
fn an_unknown_heading_leaves_the_cursor_alone() {
    let files = Files::new();
    let mut harness = Harness::new(&[files.write("a.md", &guide())]);
    harness.send(Message::SetMode(Mode::Source));
    act(&mut harness, Action::Move(Motion::DocumentEnd));
    let cursor = harness.loaded().editor.cursor();
    assert!(cursor.is_some());
    harness.send(Message::Page(render::Message::LinkClicked(
        "#沒有這節".to_owned(),
    )));
    assert!(harness.status().contains("找不到標題"));
    assert_eq!(harness.loaded().editor.cursor(), cursor);
}

#[test]
fn reaching_a_heading_does_not_start_editing_when_switching_back() {
    let files = Files::new();
    let mut harness = Harness::new(&[files.write("a.md", &guide())]);
    harness.send(Message::SetMode(Mode::Source));
    insert(&mut harness, "字");
    harness.send(Message::Page(render::Message::LinkClicked(
        "#設定".to_owned(),
    )));
    harness.send(Message::SetMode(Mode::Edit));
    assert!(!harness.loaded().editor.is_editing());
    assert!(harness.active().is_modified());
    let block = harness.heading_block("設定");
    assert_eq!(harness.top_block().0, block);
}

#[test]
fn tags_change_the_source_in_place_and_keep_the_cursor() {
    let files = Files::new();
    let source = "---\r\ntags: [Rust]\r\n---\r\n# 文件\r\n\r\n本文\r\n";
    let (mut harness, path) = shelf(&files, source);
    harness.send(Message::SetMode(Mode::Source));
    act(&mut harness, Action::Move(Motion::DocumentEnd));
    act(&mut harness, Action::Move(Motion::Up));
    super::tag_picker::open(&mut harness);
    type_key(&mut harness, "貓");
    assert_eq!(shown_source(&harness), source, "字打在小視窗，不在原文");
    add(&mut harness, "設計");
    let tagged = source.replace("[Rust]", "[Rust, 設計]");
    assert_eq!(on_disk(&path), tagged);
    assert_eq!(shown_source(&harness), tagged);
    let cursor = tagged.find("本文").expect("有本文");
    assert_eq!(harness.loaded().editor.cursor(), Some(cursor));

    insert(&mut harness, "未存的");
    tag(&mut harness, TagMessage::Remove("Rust".to_owned()));
    assert_eq!(on_disk(&path), tagged, "有未存的變更時不寫檔");
    let both = tagged.replace("Rust, ", "").replace("本文", "未存的本文");
    assert_eq!(shown_source(&harness), both);
    edit(&mut harness, editor::Message::Undo);
    edit(&mut harness, editor::Message::Undo);
    assert_eq!(shown_source(&harness), tagged);
    edit(&mut harness, editor::Message::Undo);
    assert_eq!(shown_source(&harness), source);
}

#[test]
fn organizing_waits_until_the_source_is_left() {
    let files = Files::new();
    let source = "# 甲\n\n## 乙\n\n段落\n";
    let path = files.write("books/a.md", source);
    let mut harness = with_libraries(&files, std::slice::from_ref(&path), &["books"]);
    assert!(harness.browser.can_organize());
    harness.send(Message::SetMode(Mode::Source));
    assert!(!harness.browser.can_organize());
    harness.send(Message::Organize(OrganizeMessage::Start(Start::Split)));
    assert!(harness.browser.dialog.is_none());
    assert_eq!(
        harness.status(),
        "請先從原始文字切回編輯或鎖定，再搬移、拆分或合併"
    );
    harness.send(Message::SetMode(Mode::Locked));
    assert!(harness.browser.can_organize());
}

#[test]
fn the_context_menu_never_acts_on_the_hidden_page() {
    let files = Files::new();
    let source = "# 甲\n\n## 乙\n\n段落\n";
    let path = files.write("books/a.md", source);
    let mut harness = with_libraries(&files, std::slice::from_ref(&path), &["books"]);
    let whole = harness.loaded().page.whole_selection();
    harness.send(Message::Page(render::Message::Select(whole)));
    assert!(harness.loaded().page.has_selection());
    harness.send(Message::SetMode(Mode::Source));
    act(&mut harness, Action::Move(Motion::DocumentStart));
    harness.send(Message::SelectAllKey);
    harness.send(Message::Organize(OrganizeMessage::Context {
        at: Point::new(400.0, 300.0),
        y: 100.0,
        by_key: false,
    }));
    assert!(harness.browser.organizer.context_open());
    assert!(!harness.loaded().page.has_selection());
    assert!(shows(&harness.browser, "拆分這份文件…"));
    for hidden in ["複製", "防窺", "粗體", "斜體"] {
        assert!(!shows(&harness.browser, hidden), "{hidden}");
    }
    let mut ui = Simulator::with_size(settings(), (1000.0, 700.0), harness.browser.view());
    for label in ["搬移這個段落…", "搬移這一節…", "拆分這份文件…"] {
        let _ = ui.click(label).expect("有這一項");
    }
    let started = ui
        .into_messages()
        .any(|message| matches!(message, Message::Organize(OrganizeMessage::Start(_))));
    assert!(!started, "變灰的項目點不動");
    harness.send(Message::Organize(OrganizeMessage::CloseContext));
    assert_eq!(shown_source(&harness), source);
    assert_eq!(fs::read_to_string(&path).unwrap(), source);
}
