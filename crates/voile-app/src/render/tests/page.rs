use voile_core::document::{BlockKind, Document};

use crate::render::Page;
use crate::render::model::Node;

#[test]
fn page_blocks_align_with_document_blocks() {
    let document = Document::new("# 標題\n\n段落\n\n- 清單\n\n```\ncode\n```\n");
    let page = Page::new(&document, &crate::theme::theme(false));
    assert_eq!(page.len(), document.blocks().len());
    for (index, block) in document.blocks().iter().enumerate() {
        assert_eq!(page.block_id(index), Some(block.id()));
    }
    assert_eq!(page.block_id(document.blocks().len()), None);
}

#[test]
fn sync_follows_edits_and_keeps_ids() {
    let mut document = Document::new("第一段\n\n第二段\n\n第三段\n");
    let mut page = Page::new(&document, &crate::theme::theme(false));
    let second = document.blocks()[1].id();
    let _ = document
        .replace_block(second, "改過的第二段\n\n新增的段落")
        .expect("可替換");
    page.sync(&document);
    assert_eq!(page.len(), 4);
    assert_eq!(page.block_id(1), Some(second));
    let texts: Vec<String> = (0..4)
        .map(|index| page.nodes(index)[0].plain_text())
        .collect();
    assert_eq!(texts, ["第一段", "改過的第二段", "新增的段落", "第三段"]);
}

#[test]
fn editing_a_definition_updates_links_in_other_blocks() {
    let mut document = Document::new("[連結][ref]\n\n[ref]: ./old.md\n");
    let mut page = Page::new(&document, &crate::theme::theme(false));
    assert_eq!(page.links(0), ["./old.md"]);
    let definition = document
        .blocks()
        .iter()
        .find(|block| block.kind() == BlockKind::LinkDefinitions)
        .map(voile_core::document::Block::id)
        .expect("有連結定義區塊");
    let _ = document
        .replace_block(definition, "[ref]: ./new.md")
        .expect("可替換");
    page.sync(&document);
    assert_eq!(page.links(0), ["./new.md"]);
}

#[test]
fn switching_theme_recolors_highlighted_code() {
    let document = Document::new("```rust\nfn main() {}\n```\n\n```\nplain\n```\n");
    let mut page = Page::new(&document, &crate::theme::theme(false));
    let colors = |page: &Page| match &page.nodes(0)[0] {
        Node::Code(code) => code.runs.iter().map(|run| run.color).collect::<Vec<_>>(),
        other => panic!("應為程式碼：{other:?}"),
    };
    let light = colors(&page);
    page.set_theme(&crate::theme::theme(true));
    let dark = colors(&page);
    assert_ne!(light, dark);
    page.set_theme(&crate::theme::theme(false));
    assert_eq!(colors(&page), light);
    assert!(
        matches!(&page.nodes(1)[0], Node::Code(code) if code.runs.iter().all(|run| run.color.is_none()))
    );
}

#[test]
fn empty_document_has_no_blocks() {
    let page = Page::new(&Document::new(""), &crate::theme::theme(true));
    assert_eq!(page.len(), 0);
}
