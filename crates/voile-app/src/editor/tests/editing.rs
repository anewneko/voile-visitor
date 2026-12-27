use iced::widget::text_editor::{Action, Edit, Motion};
use voile_core::document::BlockKind;

use super::{Fixture, at};
use crate::editor::Message;

const BEFORE: &str = "# 標題\n\n";
const AFTER: &str = "\n\n結尾段落。\n";

struct Sample {
    source: &'static str,
    kind: BlockKind,
    steps: fn(&mut Fixture),
}

fn samples() -> Vec<Sample> {
    vec![
        Sample {
            source: "一段文字，**粗體**與 [連結](b.md)。",
            kind: BlockKind::Paragraph,
            steps: |fixture| {
                fixture.go(Motion::DocumentEnd);
                fixture.type_text("再加一句\n第二行");
            },
        },
        Sample {
            source: "- 第一項\n- 第二項\n  - 巢狀",
            kind: BlockKind::List { ordered: false },
            steps: |fixture| {
                fixture.go(Motion::DocumentEnd);
                fixture.type_text("\n- 第三項");
                fixture.go(Motion::DocumentStart);
                fixture.go(Motion::End);
                fixture.type_text("\n\n- 插入");
            },
        },
        Sample {
            source: "```rust\nfn main() {}\n```",
            kind: BlockKind::CodeBlock { fenced: true },
            steps: |fixture| {
                fixture.go(Motion::Down);
                fixture.go(Motion::End);
                fixture.type_text("\n\n\nlet x = 1;\n# 不是標題\n- 不是清單");
            },
        },
        Sample {
            source: "| 名稱 | 值 |\n|------|----|\n| a | 1 |",
            kind: BlockKind::Table,
            steps: |fixture| {
                fixture.go(Motion::DocumentEnd);
                fixture.type_text("\n| b | 2 |");
                fixture.go(Motion::Left);
                fixture.type_text("0");
            },
        },
        Sample {
            source: "> 引言一\n> 引言二",
            kind: BlockKind::BlockQuote,
            steps: |fixture| {
                fixture.go(Motion::DocumentEnd);
                fixture.type_text("\n>\n> 第三段");
            },
        },
    ]
}

#[test]
fn editing_each_block_kind_never_splits_it() {
    for sample in samples() {
        let original = format!("{BEFORE}{}{AFTER}", sample.source);
        let mut fixture = Fixture::new(&original);
        let prefix: String = sample.source.chars().take(2).collect();
        fixture.open(&prefix);
        (sample.steps)(&mut fixture);
        fixture.go(Motion::DocumentEnd);
        fixture.type_text("\n\n");
        assert_eq!(fixture.document.blocks().len(), 3, "{}", fixture.source());
        assert_eq!(fixture.kinds()[1], sample.kind, "{}", fixture.source());
        assert!(fixture.editing().ends_with("\n\n"), "編輯框保留尾端空行");
        fixture.assert_untouched_outside(BEFORE.len(), AFTER.len());
    }
}

#[test]
fn frontmatter_stays_one_block() {
    let original = "---\ntitle: 測試\n---\n\n內文\n";
    let mut fixture = Fixture::new(original);
    fixture.open("---");
    fixture.go(Motion::Down);
    fixture.go(Motion::End);
    fixture.type_text("\ntags: [a]");
    assert_eq!(fixture.kinds()[0], BlockKind::Frontmatter);
    assert_eq!(fixture.document.blocks().len(), 2);
    fixture.assert_untouched_outside(0, "\n\n內文\n".len());
}

#[test]
fn two_enters_then_typing_splits_the_paragraph() {
    let mut fixture = Fixture::new("ab\n\nzz\n");
    fixture.open("ab");
    fixture.go(Motion::DocumentEnd);
    fixture.type_text("\n\n");
    assert_eq!(fixture.editing(), "ab\n\n");
    assert_eq!(fixture.document.blocks().len(), 2);
    fixture.type_text("c");
    assert_eq!(fixture.source(), "ab\n\nc\n\nzz\n");
    assert_eq!(fixture.editing(), "c");
    assert_eq!(fixture.cursor(), at(0, 1));
    fixture.type_text("d");
    assert_eq!(fixture.source(), "ab\n\ncd\n\nzz\n");
}

#[test]
fn splitting_in_the_middle_moves_the_editor_to_the_second_half() {
    let mut fixture = Fixture::new("abcd\n");
    fixture.open("abcd");
    fixture.go(Motion::Right);
    fixture.go(Motion::Right);
    fixture.type_text("\n\nx");
    assert_eq!(fixture.source(), "ab\n\nxcd\n");
    assert_eq!(fixture.editing(), "xcd");
    assert_eq!(fixture.cursor(), at(0, 1));
}

#[test]
fn backspace_at_start_merges_paragraphs() {
    let mut fixture = Fixture::new("ab\n\n\ncd\n");
    fixture.open("cd");
    assert!(fixture.key(Edit::Backspace));
    assert_eq!(fixture.source(), "ab\ncd\n");
    assert_eq!(fixture.editing(), "ab\ncd");
    assert_eq!(fixture.cursor(), at(1, 0));
    fixture.key(Edit::Backspace);
    assert_eq!(fixture.source(), "abcd\n");
}

#[test]
fn heading_needs_two_backspaces_to_join() {
    let mut fixture = Fixture::new("# H\n\ntext\n");
    fixture.open("text");
    fixture.key(Edit::Backspace);
    assert_eq!(fixture.source(), "# H\ntext\n");
    assert_eq!(fixture.document.blocks().len(), 2);
    assert_eq!(fixture.editing(), "text");
    assert_eq!(fixture.cursor(), at(0, 0));
    fixture.key(Edit::Backspace);
    assert_eq!(fixture.source(), "# Htext\n");
    assert_eq!(fixture.editing(), "# Htext");
    assert_eq!(fixture.cursor(), at(0, 3));
}

#[test]
fn delete_at_end_mirrors_backspace() {
    let mut fixture = Fixture::new("ab\n\ncd\n");
    fixture.open("ab");
    fixture.go(Motion::DocumentEnd);
    fixture.key(Edit::Delete);
    assert_eq!(fixture.source(), "ab\ncd\n");
    assert_eq!(fixture.editing(), "ab\ncd");
    assert_eq!(fixture.cursor(), at(0, 2));

    let mut heading = Fixture::new("# H\n\ntext\n");
    heading.open("# H");
    heading.go(Motion::DocumentEnd);
    heading.key(Edit::Delete);
    assert_eq!(heading.source(), "# H\ntext\n");
    assert_eq!(heading.document.blocks().len(), 2);
    heading.key(Edit::Delete);
    assert_eq!(heading.source(), "# Htext\n");
}

#[test]
fn crlf_documents_keep_crlf_when_editing() {
    let original = "ab\r\n\r\ncd\r\n";
    let mut fixture = Fixture::new(original);
    fixture.open("ab");
    fixture.go(Motion::DocumentEnd);
    fixture.type_text("\n\nx\ny");
    assert_eq!(fixture.source(), "ab\r\n\r\nx\r\ny\r\n\r\ncd\r\n");
    assert_eq!(fixture.editing(), "x\r\ny");
    assert_eq!(fixture.cursor(), at(1, 1));
    fixture.open("cd");
    fixture.key(Edit::Backspace);
    assert_eq!(fixture.source(), "ab\r\n\r\nx\r\ny\r\ncd\r\n");
    assert!(!fixture.source().replace("\r\n", "").contains('\n'));
}

#[test]
fn arrows_cross_block_boundaries() {
    let mut fixture = Fixture::new("abc\n\n第二段\n第二行\n\nend\n");
    fixture.open("abc");
    fixture.go(Motion::Right);
    fixture.go(Motion::Down);
    assert_eq!(fixture.editing(), "第二段\n第二行");
    assert_eq!(fixture.cursor(), at(0, 3));
    fixture.go(Motion::Down);
    assert_eq!(fixture.cursor(), at(1, 3));
    fixture.go(Motion::Down);
    assert_eq!(fixture.editing(), "end");
    assert_eq!(fixture.cursor(), at(0, 1));
    fixture.go(Motion::Left);
    fixture.go(Motion::Left);
    assert_eq!(fixture.editing(), "第二段\n第二行");
    assert_eq!(fixture.cursor(), at(1, 9));
    fixture.go(Motion::Right);
    assert_eq!(fixture.editing(), "end");
    assert_eq!(fixture.cursor(), at(0, 0));
    fixture.go(Motion::Up);
    assert_eq!(fixture.cursor(), at(1, 0));
    fixture.go(Motion::Up);
    fixture.go(Motion::Up);
    assert_eq!(fixture.editing(), "abc");
    assert_eq!(fixture.source(), "abc\n\n第二段\n第二行\n\nend\n");
}

#[test]
fn selecting_with_shift_never_crosses_blocks() {
    let mut fixture = Fixture::new("abc\n\ndef\n");
    fixture.open("abc");
    fixture.act(Action::Select(Motion::Left));
    fixture.act(Action::Select(Motion::Up));
    assert_eq!(fixture.editing(), "abc");
}

#[test]
fn escape_closes_without_touching_the_source() {
    let mut fixture = Fixture::new("abc\r\n\r\ndef");
    fixture.open("def");
    assert!(!fixture.send(Message::Close));
    assert!(fixture.state.editing().is_none());
    assert_eq!(fixture.source(), "abc\r\n\r\ndef");
    assert!(!fixture.state.is_modified());
}

#[test]
fn empty_document_starts_editing_at_the_end() {
    let mut fixture = Fixture::new("");
    fixture.send(Message::OpenEmpty);
    fixture.type_text("# 新文件\n\n內容");
    assert_eq!(fixture.source(), "# 新文件\n\n內容");
    assert_eq!(fixture.editing(), "內容");
    assert!(fixture.state.is_modified());
    let saved = fixture.document.source().to_owned();
    fixture.state.mark_saved(&saved, &fixture.document);
    assert!(!fixture.state.is_modified());
}

#[test]
fn ime_commits_and_pastes_replace_only_the_edited_range() {
    let original = "前文\n\n- 清單\n\n後文\n";
    let mut fixture = Fixture::new(original);
    fixture.open("- 清單");
    fixture.go(Motion::DocumentEnd);
    fixture.key(Edit::Paste("中文".to_owned().into()));
    fixture.key(Edit::Paste("\n- 貼上\n".to_owned().into()));
    assert_eq!(fixture.editing(), "- 清單中文\n- 貼上\n");
    fixture.assert_untouched_outside("前文\n\n".len(), "\n後文\n".len());
}
