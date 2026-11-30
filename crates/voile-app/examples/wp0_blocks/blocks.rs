use std::ops::Range;

use pulldown_cmark::{Event, Options, Parser};

pub fn split(source: &str) -> Vec<Range<usize>> {
    let mut ranges: Vec<Range<usize>> = Vec::new();
    let mut depth = 0usize;
    for (event, range) in Parser::new_ext(source, parser_options()).into_offset_iter() {
        match event {
            Event::Start(_) => {
                if depth == 0 {
                    ranges.push(range);
                }
                depth += 1;
            }
            Event::End(_) => depth = depth.saturating_sub(1),
            _ if depth == 0 => ranges.push(range),
            _ => {}
        }
    }
    let trimmed = ranges.into_iter().map(|range| trim_line_end(source, range));
    include_non_blank_gaps(source, trimmed)
}

pub fn splice(source: &str, range: Range<usize>, replacement: &str) -> String {
    let mut result = String::with_capacity(source.len() + replacement.len());
    result.push_str(&source[..range.start]);
    result.push_str(replacement);
    result.push_str(&source[range.end..]);
    result
}

fn parser_options() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES
}

fn trim_line_end(source: &str, range: Range<usize>) -> Range<usize> {
    let bytes = source.as_bytes();
    let mut end = range.end;
    while end > range.start && matches!(bytes[end - 1], b'\n' | b'\r') {
        end -= 1;
    }
    range.start..end
}

fn include_non_blank_gaps(
    source: &str,
    blocks: impl Iterator<Item = Range<usize>>,
) -> Vec<Range<usize>> {
    let mut result = Vec::new();
    let mut cursor = 0;
    for block in blocks {
        if block.start < cursor {
            continue;
        }
        push_gap(source, cursor..block.start, &mut result);
        cursor = block.end;
        result.push(block);
    }
    push_gap(source, cursor..source.len(), &mut result);
    result
}

fn push_gap(source: &str, gap: Range<usize>, result: &mut Vec<Range<usize>>) {
    let text = &source[gap.clone()];
    if text.trim().is_empty() {
        return;
    }
    let leading = text.len() - text.trim_start().len();
    let trailing = text.len() - text.trim_end().len();
    result.push(gap.start + leading..gap.end - trailing);
}

#[cfg(test)]
mod tests {
    use iced::widget::text_editor::{Action, Content, Edit};

    use super::{splice, split};

    const SAMPLES: &[&str] = &[
        "# 標題\n\n第一段中文。\n第二行  \n硬換行後。\n\n- 清單一\n- 清單二\n  - 巢狀\n\n```rust\nfn main() {\n\n    let x = 1;\n}\n```\n\n| 欄 | 值 |\n|----|----|\n| 甲 | 1 |\n\n> 引言\n>\n> 第二段\n",
        "# CRLF 標題\r\n\r\n段落一\r\n段落續行\r\n\r\n1. 一\r\n2. 二\r\n",
        "結尾沒有換行的段落",
        "\u{feff}# 有 BOM\n\n內容\n",
        "混合換行\r\n第二行\n第三行\r\n\r\n下一段\n",
        "段落\n\n[ref]: https://example.com\n\n參考 [連結][ref]\n\n---\n\n<div>\nhtml 區塊\n</div>\n",
        "\t縮排程式碼\n\t第二行\n\n後續段落\n\n\n\n",
        "- [ ] 待辦\n- [x] 完成\n\n腳註[^1]\n\n[^1]: 腳註內容\n",
    ];

    fn assert_partition(source: &str, blocks: &[std::ops::Range<usize>]) {
        let mut cursor = 0;
        for block in blocks {
            assert!(block.start >= cursor, "區塊重疊：{block:?}");
            assert!(source.is_char_boundary(block.start) && source.is_char_boundary(block.end));
            assert!(
                source[cursor..block.start].trim().is_empty(),
                "區塊之間有未涵蓋的內容：{:?}",
                &source[cursor..block.start]
            );
            cursor = block.end;
        }
        assert_eq!(source[cursor..].trim(), "");
    }

    #[test]
    fn blocks_cover_every_non_blank_byte() {
        for source in SAMPLES {
            let blocks = split(source);
            assert_ne!(blocks.len(), 0);
            assert_partition(source, &blocks);
        }
    }

    #[test]
    fn blocks_do_not_include_trailing_line_breaks() {
        for source in SAMPLES {
            for block in split(source) {
                let text = &source[block];
                assert!(!text.ends_with('\n') && !text.ends_with('\r'), "{text:?}");
            }
        }
    }

    #[test]
    fn editor_round_trip_preserves_block_text() {
        for source in SAMPLES {
            for block in split(source) {
                let text = &source[block];
                let content = Content::<iced::Renderer>::with_text(text);
                assert_eq!(content.text(), text);
            }
        }
    }

    #[test]
    fn toggling_every_block_without_edits_keeps_source_identical() {
        for source in SAMPLES {
            let mut current = (*source).to_owned();
            for index in 0..split(source).len() {
                let block = split(&current)[index].clone();
                let edited = Content::<iced::Renderer>::with_text(&current[block.clone()]).text();
                current = splice(&current, block, &edited);
            }
            assert_eq!(current.as_bytes(), source.as_bytes());
        }
    }

    #[test]
    fn editing_one_block_leaves_other_bytes_untouched() {
        for source in SAMPLES {
            let blocks = split(source);
            let target = blocks[blocks.len() / 2].clone();
            let mut content = Content::<iced::Renderer>::with_text(&source[target.clone()]);
            content.perform(Action::Move(iced::widget::text_editor::Motion::DocumentEnd));
            for ch in "，新增中文".chars() {
                content.perform(Action::Edit(Edit::Insert(ch)));
            }
            let edited = splice(source, target.clone(), &content.text());
            assert_eq!(&edited[..target.start], &source[..target.start]);
            assert!(edited.ends_with(&source[target.end..]));
            assert!(edited[target.start..].starts_with(&source[target.clone()]));
        }
    }

    #[test]
    fn enter_in_crlf_block_inserts_lf_only() {
        let text = "第一行\r\n第二行";
        let mut content = Content::<iced::Renderer>::with_text(text);
        content.perform(Action::Move(iced::widget::text_editor::Motion::DocumentEnd));
        content.perform(Action::Edit(Edit::Enter));
        content.perform(Action::Edit(Edit::Insert('三')));
        assert_eq!(content.text(), "第一行\r\n第二行\n三");
    }
}
