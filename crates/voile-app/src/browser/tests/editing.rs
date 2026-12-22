use iced::keyboard::key::{Code, Named, Physical};
use iced::keyboard::{self, Key, Modifiers};
use iced::widget::Id;
use iced::widget::text_editor::{Action, Edit};
use iced::{Event, Point, Settings, Size, mouse};
use iced_test::core::input_method;
use iced_test::simulator::Simulator;

use super::harness::{Files, Harness, double_click_elapsed, long_document};
use crate::browser::Message;
use crate::browser::sidebar::SidebarMessage;
use crate::editor::{self, EDITOR_ID};
use crate::render::DEFAULT_FONT;

const WINDOW: (f32, f32) = (1000.0, 700.0);

fn settings() -> Settings {
    Settings {
        default_font: DEFAULT_FONT,
        fonts: crate::render::bundled_fonts(),
        ..Settings::default()
    }
}

fn simulator(harness: &Harness) -> Simulator<'_, Message> {
    Simulator::with_size(settings(), WINDOW, harness.browser.view())
}

fn press_at(harness: &Harness, at: Point) -> Vec<Message> {
    let mut ui = simulator(harness);
    ui.point_at(at);
    let _ = ui.simulate([
        Event::Mouse(mouse::Event::CursorMoved { position: at }),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        double_click_elapsed(),
    ]);
    ui.into_messages()
        .filter(|message| !matches!(message, Message::DragEnded))
        .collect()
}

fn block_bounds(harness: &Harness, index: usize) -> iced::Rectangle {
    let id = harness
        .loaded()
        .page
        .container_id(index)
        .cloned()
        .expect("有區塊");
    simulator(harness).find(id).expect("找得到區塊").bounds()
}

fn send_all(harness: &mut Harness, messages: Vec<Message>) {
    for message in messages {
        harness.send(message);
    }
}

fn editing(harness: &Harness) -> Option<String> {
    let loaded = harness.loaded();
    let (range, _, _) = loaded.editor.editing()?;
    Some(loaded.document.source()[range.to_range()].to_owned())
}

fn cursor_line(harness: &Harness) -> usize {
    let (_, _, cursor) = harness.loaded().editor.editing().expect("正在編輯");
    cursor.position.line
}

fn open_block(harness: &mut Harness, index: usize) {
    let block = harness.loaded().document.blocks()[index].id();
    harness.send(Message::Editor(editor::Message::Open {
        block,
        at: Point::ORIGIN,
        size: Size::new(100.0, 20.0),
    }));
}

fn with_focused_editor(harness: &Harness, events: Vec<Event>, text: &str) -> Vec<Message> {
    let mut ui = simulator(harness);
    ui.click(Id::new(EDITOR_ID)).expect("找得到編輯框");
    let _ = ui.simulate(events);
    let _ = ui.typewrite(text);
    ui.into_messages().collect()
}

#[test]
fn clicking_a_block_opens_the_editor_near_the_click() {
    let files = Files::new();
    let path = files.write("a.md", "# 標題\n\n- 第一項\n- 第二項\n- 第三項\n\n結尾\n");
    let mut harness = Harness::new(&[path]);
    let bounds = block_bounds(&harness, 1);
    let at = Point::new(bounds.x + 40.0, bounds.y + bounds.height * 0.85);
    let messages = press_at(&harness, at);
    assert!(
        messages
            .iter()
            .any(|message| matches!(message, Message::Editor(editor::Message::Open { .. }))),
        "{messages:?}"
    );
    send_all(&mut harness, messages);
    assert_eq!(
        editing(&harness).as_deref(),
        Some("- 第一項\n- 第二項\n- 第三項")
    );
    assert_eq!(cursor_line(&harness), 2);
    assert!(simulator(&harness).find(Id::new(EDITOR_ID)).is_ok());
}

#[test]
fn clicking_beside_a_link_edits_but_the_link_itself_navigates() {
    let files = Files::new();
    let path = files.write("a.md", "[另一份](b.md) 後面的文字\n");
    let mut harness = Harness::new(&[path]);
    let bounds = block_bounds(&harness, 0);
    let on_link = press_at(&harness, Point::new(bounds.x + 6.0, bounds.y + 10.0));
    assert!(
        !on_link
            .iter()
            .any(|message| matches!(message, Message::Editor(_))),
        "{on_link:?}"
    );
    let beside = press_at(&harness, Point::new(bounds.x + 400.0, bounds.y + 10.0));
    send_all(&mut harness, beside);
    assert_eq!(
        editing(&harness).as_deref(),
        Some("[另一份](b.md) 後面的文字")
    );
}

#[test]
fn escape_closes_the_editor_and_keeps_every_byte() {
    let files = Files::new();
    let original = "第一段\r\n\r\n第二段\r\n";
    let path = files.write("a.md", original);
    let mut harness = Harness::new(&[path]);
    open_block(&mut harness, 1);
    let mut ui = simulator(&harness);
    ui.click(Id::new(EDITOR_ID)).expect("找得到編輯框");
    let _ = ui.tap_key(Named::Escape);
    let messages: Vec<Message> = ui.into_messages().collect();
    assert!(messages.contains(&Message::Editor(editor::Message::Close)));
    send_all(&mut harness, messages);
    assert!(editing(&harness).is_none());
    assert_eq!(harness.loaded().document.source(), original);
}

#[test]
fn arrow_keys_move_the_editor_to_the_next_block() {
    let files = Files::new();
    let path = files.write("a.md", "第一段\n\n第二段\n");
    let mut harness = Harness::new(&[path]);
    open_block(&mut harness, 0);
    let mut ui = simulator(&harness);
    ui.click(Id::new(EDITOR_ID)).expect("找得到編輯框");
    let _ = ui.tap_key(Named::ArrowDown);
    let messages: Vec<Message> = ui.into_messages().collect();
    send_all(&mut harness, messages);
    assert_eq!(editing(&harness).as_deref(), Some("第二段"));
}

#[test]
fn ime_input_only_changes_the_edited_block() {
    let samples = [
        "一段文字，**粗體**。",
        "- 清單一\n- 清單二",
        "| 名稱 | 值 |\n|------|----|\n| a | 1 |",
        "```rust\nfn main() {}\n```",
        "> 引言",
        "## 標題",
    ];
    for sample in samples {
        let files = Files::new();
        let before = "# 開頭\n\n";
        let after = "\n\n結尾段落。\n";
        let path = files.write("a.md", &format!("{before}{sample}{after}"));
        let mut harness = Harness::new(&[path]);
        open_block(&mut harness, 1);
        let ime = vec![
            Event::InputMethod(input_method::Event::Opened),
            Event::InputMethod(input_method::Event::Preedit(
                "ㄓㄨㄥ".to_owned(),
                Some(0.."ㄓㄨㄥ".len()),
            )),
            Event::InputMethod(input_method::Event::Preedit(String::new(), None)),
            Event::InputMethod(input_method::Event::Commit("中文".to_owned())),
        ];
        let messages = with_focused_editor(&harness, ime, "ab");
        let committed = Message::Editor(editor::Message::Action(Action::Edit(Edit::Paste(
            "中文".to_owned().into(),
        ))));
        assert!(
            messages.contains(&committed)
                || messages
                    .iter()
                    .any(|message| matches!(message, Message::Editor(editor::Message::Inline(_))))
        );
        send_all(&mut harness, messages);
        let source = harness.loaded().document.source();
        assert!(
            source.starts_with(before) && source.ends_with(after),
            "{source}"
        );
        let edited = &source[before.len()..source.len() - after.len()];
        assert_eq!(edited.replacen("中文ab", "", 1), sample, "{edited}");
        assert_eq!(harness.loaded().document.blocks().len(), 3, "{source}");
    }
}

#[test]
fn ime_cursor_area_follows_the_scrolled_editor() {
    let files = Files::new();
    let path = files.write("long.md", &long_document("長文", &["甲", "乙", "丙"]));
    let mut harness = Harness::new(&[path]);
    let index = harness.heading_block("乙") + 3;
    open_block(&mut harness, index);
    let far = harness
        .input_method_cursor()
        .expect("編輯框聚焦時要求輸入法");
    assert!(far.y > WINDOW.1, "捲動前編輯框在畫面外：{far:?}");
    harness.scroll_to(index);
    let near = harness
        .input_method_cursor()
        .expect("編輯框聚焦時要求輸入法");
    assert!(
        near.y > 0.0 && near.y < 250.0,
        "捲動後游標區應在畫面上方：{near:?}"
    );
}

#[test]
fn scrollbar_clicks_keep_editing_but_margin_clicks_close() {
    let files = Files::new();
    let path = files.write("long.md", &long_document("長文", &["甲"]));
    let mut harness = Harness::new(&[path]);
    harness.send(Message::Sidebar(SidebarMessage::Toggle));
    open_block(&mut harness, 1);
    let on_scrollbar = press_at(&harness, Point::new(WINDOW.0 - 4.0, 400.0));
    assert!(
        !on_scrollbar.contains(&Message::Editor(editor::Message::Close)),
        "{on_scrollbar:?}"
    );
    let on_margin = press_at(&harness, Point::new(20.0, 400.0));
    assert!(on_margin.contains(&Message::Editor(editor::Message::Close)));
    send_all(&mut harness, on_margin);
    assert!(editing(&harness).is_none());
}

#[test]
fn undo_shortcut_leaves_the_document_alone_while_the_address_bar_has_focus() {
    let files = Files::new();
    let path = files.write("a.md", "abc\n");
    let mut harness = Harness::new(&[path]);
    open_block(&mut harness, 0);
    harness.send(Message::Editor(editor::Message::Action(Action::Edit(
        Edit::Insert('x'),
    ))));
    assert_eq!(harness.loaded().document.source(), "xabc\n");
    harness.send(Message::FocusAddress);
    harness.send(Message::UndoKey { redo: false });
    assert_eq!(harness.loaded().document.source(), "xabc\n");
    open_block(&mut harness, 0);
    harness.send(Message::UndoKey { redo: false });
    assert_eq!(harness.loaded().document.source(), "abc\n");
    harness.send(Message::UndoKey { redo: true });
    assert_eq!(harness.loaded().document.source(), "xabc\n");
}

#[test]
fn empty_documents_offer_a_place_to_start_typing() {
    let files = Files::new();
    let path = files.write("empty.md", "");
    let mut harness = Harness::new(&[path]);
    let mut ui = simulator(&harness);
    let _ = ui.click("空白文件，點這裡開始輸入").expect("顯示提示");
    let messages: Vec<Message> = ui.into_messages().collect();
    assert!(messages.contains(&Message::Editor(editor::Message::OpenEmpty)));
    send_all(&mut harness, messages);
    let messages = with_focused_editor(&harness, Vec::new(), "hi");
    send_all(&mut harness, messages);
    assert_eq!(harness.loaded().document.source(), "hi");
}

fn ctrl_key(c: &str, code: Code) -> Event {
    Event::Keyboard(keyboard::Event::KeyPressed {
        key: Key::Character(c.into()),
        modified_key: Key::Character(c.into()),
        physical_key: Physical::Code(code),
        location: keyboard::Location::Standard,
        modifiers: Modifiers::CTRL,
        text: None,
        repeat: false,
    })
}

#[test]
fn ctrl_b_bolds_in_the_inline_editor_and_toggles_the_tree_elsewhere() {
    let files = Files::new();
    let path = files.write("a.md", "前段\n\nhello world\n\n- 清單\n");
    let mut harness = Harness::new(&[path]);
    let toggle = || Message::Shortcut(Box::new(Message::Sidebar(SidebarMessage::Toggle)));
    let shown = harness.browser.sidebar.is_shown();
    harness.send(toggle());
    assert_ne!(
        harness.browser.sidebar.is_shown(),
        shown,
        "不在編輯時切換檔案樹"
    );
    harness.send(toggle());

    open_block(&mut harness, 1);
    let mut ui = simulator(&harness);
    ui.click(Id::new(EDITOR_ID)).expect("找得到編輯框");
    let _ = ui.simulate([ctrl_key("ㄖ", Code::KeyB)]);
    let messages: Vec<Message> = ui.into_messages().collect();
    send_all(&mut harness, messages);
    harness.send(toggle());
    assert_eq!(
        harness.browser.sidebar.is_shown(),
        shown,
        "行內編輯中不切換"
    );
    assert!(
        harness.loaded().document.source().contains("**"),
        "注音鍵盤下 Ctrl+B 也加粗：{:?}",
        harness.loaded().document.source()
    );

    harness.send(Message::FocusAddress);
    harness.send(toggle());
    assert_ne!(
        harness.browser.sidebar.is_shown(),
        shown,
        "焦點在網址列時切換"
    );
    harness.send(toggle());

    open_block(&mut harness, 2);
    assert!(!harness.loaded().editor.is_inline());
    harness.send(toggle());
    assert_ne!(
        harness.browser.sidebar.is_shown(),
        shown,
        "原文編輯框照舊切換"
    );
}
