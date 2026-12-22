mod drag;
mod geometry;
mod gesture;
mod text;
mod wrap;

use iced::{Rectangle, Settings};
use iced_test::simulator::Simulator;

use super::{PieceKey, Selection, Spot};
use crate::render::{DEFAULT_FONT, Page};

const WINDOW: (f32, f32) = (1000.0, 800.0);

const MIXED: &str = "# 標題\n\n段落**粗體**與 `code`。\n\n- 項目一\n- [ ] 待辦二\n  - 巢狀三\n\n> 引言一\n>\n> 引言二\n\n| 甲 | 乙 |\n|----|----|\n| 1 | 2 |\n\n```rust\nfn main() {}\nlet x = 1;\n```\n";

fn page(source: &str) -> Page {
    Page::new(
        &voile_core::document::Document::new(source),
        &crate::theme::theme(false),
    )
}

fn settings() -> Settings {
    Settings {
        default_font: DEFAULT_FONT,
        fonts: crate::render::bundled_fonts(),
        ..Settings::default()
    }
}

fn block_bounds(page: &Page, index: usize) -> Rectangle {
    let mut ui = Simulator::with_size(settings(), WINDOW, page.view());
    let id = page.container_id(index).cloned().expect("區塊有容器 Id");
    ui.find(id).expect("找得到區塊容器").bounds()
}

fn spot(block: usize, piece: usize, offset: usize) -> Spot {
    Spot {
        key: PieceKey { block, piece },
        offset,
    }
}

fn select(page: &mut Page, anchor: Spot, focus: Spot) {
    page.set_selection(Some(Selection { anchor, focus }));
}
