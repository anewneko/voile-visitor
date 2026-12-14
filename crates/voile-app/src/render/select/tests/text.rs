use super::{MIXED, page, select, spot};
use crate::render::select::text::plain_text;
use crate::render::select::{PieceKey, Selection, count};

#[test]
fn copying_everything_joins_blocks_with_newlines_and_cells_with_tabs() {
    let mut page = page(MIXED);
    assert_eq!(page.len(), 6);
    select(&mut page, spot(0, 0, 0), spot(5, 0, usize::MAX));
    assert_eq!(
        page.selected_text().as_deref(),
        Some(
            "標題\n段落粗體與 code。\n項目一\n待辦二\n巢狀三\n引言一\n引言二\n甲\t乙\n1\t2\nfn main() {}\nlet x = 1;"
        )
    );
}

#[test]
fn partial_selection_cuts_the_first_and_last_pieces() {
    let mut page = page(MIXED);
    select(&mut page, spot(2, 1, 3), spot(1, 0, 6));
    assert_eq!(
        page.selected_text().as_deref(),
        Some("粗體與 code。\n項目一\n待")
    );
}

#[test]
fn starting_at_the_end_of_a_piece_does_not_copy_a_leading_newline() {
    let mut page = page("第一段\n\n第二段\n");
    select(&mut page, spot(0, 0, "第一段".len()), spot(1, 0, 3));
    assert_eq!(page.selected_text().as_deref(), Some("第"));
}

#[test]
fn offsets_inside_a_character_are_rounded_down() {
    let mut page = page("中文字\n");
    select(&mut page, spot(0, 0, 1), spot(0, 0, 5));
    assert_eq!(page.selected_text().as_deref(), Some("中"));
}

#[test]
fn empty_selection_is_dropped() {
    let mut page = page("文字\n");
    select(&mut page, spot(0, 0, 3), spot(0, 0, 3));
    assert!(!page.has_selection());
    assert_eq!(page.selected_text(), None);
}

#[test]
fn editing_the_document_clears_the_selection() {
    let mut page = page("文字\n");
    select(&mut page, spot(0, 0, 0), spot(0, 0, 3));
    page.sync(&voile_core::document::Document::new("新的文字\n"));
    assert!(!page.has_selection());
}

#[test]
fn piece_count_matches_the_plain_text_pieces_for_every_block() {
    let page = page(crate::render::tests::SAMPLE);
    for index in 0..page.len() {
        let nodes = page.shown_nodes(index);
        assert_eq!(count(nodes), plain_text(nodes).len(), "第 {index} 個區塊");
    }
}

#[test]
fn within_reports_the_range_of_each_piece() {
    let selection = Selection {
        anchor: spot(3, 1, 5),
        focus: spot(1, 2, 4),
    };
    let key = |block, piece| PieceKey { block, piece };
    assert_eq!(selection.within(key(1, 1)), None);
    assert_eq!(selection.within(key(1, 2)), Some((4, usize::MAX)));
    assert_eq!(selection.within(key(2, 0)), Some((0, usize::MAX)));
    assert_eq!(selection.within(key(3, 1)), Some((0, 5)));
    assert_eq!(selection.within(key(3, 2)), None);
}

#[test]
fn task_markers_point_at_the_character_inside_the_brackets() {
    let source = "- [ ] 一\n- [x] 二\n  - [X] 三\n- 四\n";
    let page = page(source);
    let mut markers = Vec::new();
    collect_markers(page.nodes(0), &mut markers);
    let marks: Vec<char> = markers
        .iter()
        .map(|&at| source[at..].chars().next().unwrap())
        .collect();
    assert_eq!(marks, [' ', 'x', 'X']);

    let quoted = "> - [ ] 引言裡的待辦\n";
    let page = super::page(quoted);
    let mut markers = Vec::new();
    collect_markers(page.nodes(0), &mut markers);
    assert_eq!(markers.len(), 1);
    assert_eq!(&quoted[markers[0] - 1..=markers[0] + 1], "[ ]");
}

fn collect_markers(nodes: &[crate::render::model::Node], out: &mut Vec<usize>) {
    use crate::render::model::Node;
    for node in nodes {
        match node {
            Node::List { items, .. } => {
                for item in items {
                    out.extend(item.marker);
                    collect_markers(&item.body, out);
                }
            }
            Node::Quote(body) | Node::Footnote { body, .. } => collect_markers(body, out),
            _ => {}
        }
    }
}
