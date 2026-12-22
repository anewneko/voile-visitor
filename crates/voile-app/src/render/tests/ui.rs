use iced::widget::text;
use iced::{Element, Point, Settings};
use iced_test::simulator::{self, Simulator};

use super::page;
use crate::render::{DEFAULT_FONT, Message, Page};

const WINDOW: (f32, f32) = (1000.0, 800.0);

fn settings() -> Settings {
    Settings {
        default_font: DEFAULT_FONT,
        fonts: crate::render::bundled_fonts(),
        ..Settings::default()
    }
}

fn click_in_block(page: &Page, index: usize, dx: f32, dy: f32) -> Vec<Message> {
    let mut ui = Simulator::with_size(settings(), WINDOW, page.view());
    let id = page.container_id(index).cloned().expect("區塊有容器 Id");
    let bounds = ui.find(id).expect("找得到區塊容器").bounds();
    ui.point_at(Point::new(bounds.x + dx, bounds.y + dy));
    let _ = ui.simulate(simulator::click());
    ui.into_messages().collect()
}

fn clicked(target: &str) -> Vec<Message> {
    vec![Message::LinkClicked(target.to_owned())]
}

#[test]
fn clicking_link_text_emits_its_target() {
    let page = page("[另一份文件](./other.md#安裝) 之後的文字");
    assert_eq!(
        click_in_block(&page, 0, 6.0, 10.0),
        clicked("./other.md#安裝")
    );
}

#[test]
fn clicking_reference_link_emits_resolved_target() {
    let page = page("[參考式連結][Ref]\n\n[ref]: ./ref.md\n");
    assert_eq!(click_in_block(&page, 0, 6.0, 10.0), clicked("./ref.md"));
}

#[test]
fn clicking_plain_text_emits_nothing() {
    let page = page("普通的文字，後面才是 [連結](./a.md)");
    assert_eq!(click_in_block(&page, 0, 6.0, 10.0), Vec::new());
}

#[test]
fn clicking_links_inside_heading_list_and_table() {
    let page = page(
        "## [標題連結](./h.md)\n\n- [清單連結](./list.md)\n\n| [表頭連結](./table.md) |\n|--|\n| 內容 |\n",
    );
    assert_eq!(click_in_block(&page, 0, 8.0, 14.0), clicked("./h.md"));
    assert_eq!(click_in_block(&page, 1, 34.0, 10.0), clicked("./list.md"));
    assert_eq!(click_in_block(&page, 2, 20.0, 14.0), clicked("./table.md"));
}

#[test]
fn view_with_lets_caller_replace_a_block() {
    let page = page("第一段\n\n第二段\n\n第三段\n");
    let mut seen = Vec::new();
    let element: Element<'_, Message> = page.view_with(
        |message| message,
        |index, id, rendered| {
            seen.push((index, id));
            if index == 1 {
                text("編輯中的區塊").into()
            } else {
                rendered
            }
        },
    );
    let mut ui = Simulator::with_size(settings(), WINDOW, element);
    assert!(ui.find("編輯中的區塊").is_ok());
    let expected: Vec<_> = (0..3)
        .map(|index| (index, page.block_id(index).expect("有區塊")))
        .collect();
    assert_eq!(seen, expected);
}

#[test]
fn page_renders_in_both_themes_without_panicking() {
    let source = crate::render::tests::SAMPLE;
    for theme in [crate::theme::theme(false), crate::theme::theme(true)] {
        let document = voile_core::document::Document::new(source);
        let page = Page::new(&document, &theme);
        let mut ui = Simulator::with_size(settings(), WINDOW, page.view());
        let _ = ui.snapshot(&theme).expect("可截圖");
    }
}
