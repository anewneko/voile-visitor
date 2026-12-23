use iced::advanced::widget::Operation;
use iced::advanced::widget::operation::{Outcome, black_box};
use iced::widget::text_editor::Motion;
use iced::{Pixels, Size};
use iced_test::core::renderer::Headless;
use iced_test::futures::futures::executor::block_on;
use iced_test::runtime::user_interface::{Cache, UserInterface};

use super::Fixture;
use crate::editor::view;
use crate::render::{BlockBounds, DEFAULT_FONT, PageLayout, Zoom};

const WINDOW: Size = Size::new(900.0, 2000.0);
const SOURCE: &str = "# 第一章 Title\n\n\
    段落有 **粗體**、*斜體*、`code`、[連結](https://example.com)、>!防窺 **pw**!< 與 ~~刪除~~，\
    中文和 English 混排，長度足以折成兩行以上，好確認折行位置也和渲染畫面相同。\n\n\
    ## 第二節\n\n### 小節 `x`\n\n最後一段。\n";

fn measure(fixture: &Fixture, zoom: Zoom) -> PageLayout {
    let mut renderer = block_on(iced::Renderer::new(DEFAULT_FONT, Pixels(16.0), None))
        .expect("可建立無視窗渲染器");
    let element = view(
        &fixture.state,
        &fixture.document,
        &fixture.page,
        false,
        |_| (),
        |_| (),
        None,
        zoom,
        true,
    );
    let mut ui = UserInterface::build(element, WINDOW, Cache::new(), &mut renderer);
    let mut measure = fixture.page.measure_operation();
    ui.operate(&renderer, &mut black_box(&mut measure));
    match measure.finish() {
        Outcome::Some(layout) => layout,
        _ => panic!("量測應有結果"),
    }
}

fn assert_same(rendered: &[BlockBounds], editing: &[BlockBounds], what: &str) {
    assert_eq!(rendered.len(), editing.len());
    for (index, (a, b)) in rendered.iter().zip(editing).enumerate() {
        assert!(
            (a.top - b.top).abs() < 0.5 && (a.height - b.height).abs() < 0.5,
            "{what}：第 {index} 個區塊進入編輯後位置改變，渲染 {a:?}，編輯 {b:?}"
        );
    }
}

fn check(starting: &str, zoom: Zoom) {
    let mut fixture = Fixture::new(SOURCE);
    let rendered = measure(&fixture, zoom);
    fixture.open(starting);
    assert!(fixture.state.is_inline());
    let editing = measure(&fixture, zoom);
    assert_same(&rendered.blocks, &editing.blocks, starting);
}

#[test]
fn entering_a_paragraph_or_heading_keeps_every_block_in_place() {
    for zoom in [Zoom::default(), Zoom::from_percent(150)] {
        for starting in ["# 第一章", "段落有", "## 第二節", "### 小節", "最後一段"] {
            check(starting, zoom);
        }
    }
}

#[test]
fn placing_the_caret_in_plain_text_keeps_the_paragraph_in_place() {
    let mut fixture = Fixture::new(SOURCE);
    let rendered = measure(&fixture, Zoom::default());
    fixture.open("段落有");
    fixture.go(Motion::Right);
    let editing = measure(&fixture, Zoom::default());
    assert_same(&rendered.blocks, &editing.blocks, "游標在純文字");
}
