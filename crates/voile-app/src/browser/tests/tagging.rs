use std::fs;
use std::path::Path;

use iced::{Point, Size};
use iced_test::simulator::Simulator;
use voile_core::draft::ContentHash;

use super::harness::{Files, Harness};
use super::search::{settings, with_libraries};
use crate::browser::tagging::TagMessage;
use crate::browser::watching::Event;
use crate::browser::{Browser, Message};
use crate::conflict::Prompt;
use crate::editor;

const WINDOW: (f32, f32) = (1000.0, 700.0);

pub(super) fn tag(harness: &mut Harness, message: TagMessage) {
    harness.send(Message::Tagging(message));
}

pub(super) fn add(harness: &mut Harness, text: &str) {
    tag(harness, TagMessage::Open);
    tag(harness, TagMessage::Input(text.to_owned()));
    tag(harness, TagMessage::Submit);
    tag(harness, TagMessage::Close);
}

pub(super) fn shows(browser: &Browser, label: &str) -> bool {
    let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
    ui.find(label).is_ok()
}

pub(super) fn clicked(browser: &Browser, label: &str) -> Vec<Message> {
    let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
    let _ = ui
        .click(label)
        .unwrap_or_else(|_| panic!("找得到「{label}」"));
    ui.into_messages().collect()
}

pub(super) fn on_disk(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

pub(super) fn source(harness: &Harness) -> &str {
    harness.loaded().document.source()
}

#[test]
fn the_tag_bar_appears_only_for_documents_in_a_library() {
    let files = Files::new();
    let inside = files.write("books/a.md", "---\ntags: [甲標籤]\n---\n# 文件\n");
    let outside = files.write("x.md", "# 外面\n");
    let mut harness = with_libraries(&files, &[inside, outside], &["books"]);
    assert!(shows(&harness.browser, "甲標籤"));
    assert!(shows(&harness.browser, "歸檔"));
    harness.send(Message::TabPressed(harness.browser.tabs[1].id));
    assert!(!shows(&harness.browser, "歸檔"));
    harness.send(Message::Library(
        crate::browser::library::LibraryMessage::Open,
    ));
    assert!(!shows(&harness.browser, "歸檔"));
}

#[test]
fn tags_are_written_at_once_when_nothing_is_unsaved() {
    let files = Files::new();
    let path = files.write("books/a.md", "# 文件\n\n本文\n");
    let mut harness = with_libraries(&files, std::slice::from_ref(&path), &["books"]);
    add(&mut harness, "rust，筆記 #待辦");
    let tagged = "---\ntags: [rust, 筆記, 待辦]\n---\n# 文件\n\n本文\n";
    assert_eq!(on_disk(&path), tagged);
    assert_eq!(source(&harness), tagged);
    assert!(!harness.active().is_modified());
    assert_eq!(
        harness.status(),
        "已新增標籤「rust」「筆記」「待辦」並寫入檔案"
    );
    assert_eq!(harness.loaded().base, ContentHash::of(tagged));
    harness.send(Message::Watch(Event::Changed(vec![path.clone()])));
    assert_eq!(harness.loaded().prompt, None);
    assert!(!harness.status().contains("外部修改"));

    add(&mut harness, "RUST");
    assert_eq!(harness.status(), "已經有標籤「rust」");
    tag(&mut harness, TagMessage::Remove("筆記".to_owned()));
    assert_eq!(
        on_disk(&path),
        "---\ntags: [rust, 待辦]\n---\n# 文件\n\n本文\n"
    );
    assert_eq!(harness.store().load(&path).unwrap(), None);
}

#[test]
fn a_tag_change_is_one_undoable_edit() {
    let files = Files::new();
    let original = "---\ntitle: 甲\n---\n# 文件\n";
    let path = files.write("books/a.md", original);
    let mut harness = with_libraries(&files, std::slice::from_ref(&path), &["books"]);
    add(&mut harness, "新標籤");
    assert_ne!(source(&harness), original);
    harness.send(Message::Editor(editor::Message::Undo));
    assert_eq!(source(&harness), original);
    assert!(harness.active().is_modified());
    assert_ne!(on_disk(&path), original);
}

#[test]
fn with_unsaved_changes_only_the_tab_text_changes() {
    let files = Files::new();
    let path = files.write("books/a.md", "# 文件\n\n本文\n");
    let mut harness = with_libraries(&files, std::slice::from_ref(&path), &["books"]);
    harness.type_at_start(1, "改");
    add(&mut harness, "草稿中");
    assert_eq!(on_disk(&path), "# 文件\n\n本文\n");
    assert_eq!(
        source(&harness),
        "---\ntags: [草稿中]\n---\n# 文件\n\n改本文\n"
    );
    assert!(harness.active().is_modified());
    assert_eq!(harness.status(), "已新增標籤「草稿中」，儲存後才會寫入檔案");
    assert!(harness.loaded().editor.cursor().is_none());
    let draft = harness.store().load(&path).unwrap().expect("有草稿");
    assert!(draft.text.contains("tags: [草稿中]"));
    harness.send(Message::Save);
    assert!(on_disk(&path).contains("tags: [草稿中]"));
}

#[test]
fn editing_ends_before_the_tags_change() {
    let files = Files::new();
    let path = files.write("books/a.md", "# 文件\n\n本文\n");
    let mut harness = with_libraries(&files, std::slice::from_ref(&path), &["books"]);
    let block = harness.loaded().document.blocks()[1].id();
    harness.send(Message::Editor(editor::Message::Open {
        block,
        at: Point::ORIGIN,
        size: Size::new(100.0, 20.0),
    }));
    assert!(harness.loaded().editor.cursor().is_some());
    add(&mut harness, "甲");
    assert!(harness.loaded().editor.cursor().is_none());
    assert_eq!(on_disk(&path), "---\ntags: [甲]\n---\n# 文件\n\n本文\n");
}

#[test]
fn locked_tabs_can_still_be_tagged_and_archived() {
    let files = Files::new();
    let path = files.write("books/a.md", "---\ntags: [甲]\n---\n# 文件\n");
    let mut harness = with_libraries(&files, std::slice::from_ref(&path), &["books"]);
    harness.send(Message::ToggleLock);
    assert!(
        clicked(&harness.browser, "歸檔").contains(&Message::Tagging(TagMessage::ToggleArchived))
    );
    tag(&mut harness, TagMessage::ToggleArchived);
    assert_eq!(
        on_disk(&path),
        "---\ntags: [甲]\narchived: true\n---\n# 文件\n"
    );
    assert_eq!(harness.status(), "已歸檔並寫入檔案");
    assert!(shows(&harness.browser, "已歸檔"));
    assert!(shows(&harness.browser, "取消歸檔"));
    add(&mut harness, "乙");
    tag(&mut harness, TagMessage::ToggleArchived);
    assert_eq!(on_disk(&path), "---\ntags: [甲, 乙]\n---\n# 文件\n");
    assert!(harness.active().is_locked());
}

#[test]
fn a_prompt_on_the_tab_disables_the_tag_bar() {
    let files = Files::new();
    let path = files.write("books/a.md", "# 文件\n\n本文\n");
    let mut harness = with_libraries(&files, std::slice::from_ref(&path), &["books"]);
    harness.type_at_start(1, "改");
    harness.send(Message::CloseActiveTab);
    assert_eq!(harness.prompt(), Some(Prompt::Close));
    assert_eq!(clicked(&harness.browser, "歸檔"), []);
    add(&mut harness, "甲");
    tag(&mut harness, TagMessage::ToggleArchived);
    assert!(!source(&harness).contains("---"));
}

#[test]
fn frontmatter_that_cannot_be_edited_is_left_alone_with_a_reason() {
    let files = Files::new();
    let original = "---\ntags: [unclosed\n---\n# 文件\n";
    let path = files.write("books/a.md", original);
    let mut harness = with_libraries(&files, std::slice::from_ref(&path), &["books"]);
    add(&mut harness, "甲");
    assert_eq!(on_disk(&path), original);
    assert_eq!(source(&harness), original);
    assert!(
        harness
            .status()
            .starts_with("無法修改：frontmatter 不是有效的 YAML")
    );
}

#[test]
fn quoted_tags_keep_their_spaces() {
    let files = Files::new();
    let path = files.write("books/a.md", "# 文件\n");
    let mut harness = with_libraries(&files, std::slice::from_ref(&path), &["books"]);
    add(&mut harness, "讀書 \"to read\" 「科幻 小說");
    assert_eq!(
        on_disk(&path),
        "---\ntags: [讀書, to read, 科幻 小說]\n---\n# 文件\n"
    );
    assert_eq!(
        harness.status(),
        "已新增標籤「讀書」「to read」「科幻 小說」並寫入檔案"
    );
}

#[test]
fn removing_what_the_bar_added_restores_the_original_text() {
    let files = Files::new();
    let original = "# 文件\n\n本文\n";
    let path = files.write("books/a.md", original);
    let mut harness = with_libraries(&files, std::slice::from_ref(&path), &["books"]);
    tag(&mut harness, TagMessage::ToggleArchived);
    add(&mut harness, "甲");
    assert_eq!(
        on_disk(&path),
        "---\narchived: true\ntags: [甲]\n---\n# 文件\n\n本文\n"
    );
    tag(&mut harness, TagMessage::ToggleArchived);
    tag(&mut harness, TagMessage::Remove("甲".to_owned()));
    assert_eq!(on_disk(&path), original);
    assert_eq!(source(&harness), original);
    tag(&mut harness, TagMessage::ToggleArchived);
    assert_eq!(on_disk(&path), "---\narchived: true\n---\n# 文件\n\n本文\n");
}
