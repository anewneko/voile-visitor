use iced::advanced::image::Handle;
use iced::advanced::mouse::Cursor;
use iced::advanced::renderer::{Headless, Style};
use iced::{Color, Pixels, Point, Settings, Size};
use iced_test::futures::futures::executor::block_on;
use iced_test::runtime::user_interface::{Cache, UserInterface};
use iced_test::simulator::{self, Simulator};
use voile_core::document::Document;

use super::{page, paragraph_runs, text_of};
use crate::i18n::images::Failure;
use crate::i18n::{is_chinese, set_pseudo};
use crate::render::model::{Mark, Node};
use crate::render::picture::{ImageSpec, Media, PLACEHOLDER, Picture, Shown};
use crate::render::{DEFAULT_FONT, Message, Page, PieceKey, Selection, Spot, Zoom};

const WINDOW: (f32, f32) = (1000.0, 1400.0);

fn settings() -> Settings {
    Settings {
        default_font: DEFAULT_FONT,
        fonts: crate::render::bundled_fonts(),
        ..Settings::default()
    }
}

fn solid(width: u16, height: u16, rgba: [u8; 4]) -> Picture {
    let pixels = rgba.repeat(usize::from(width) * usize::from(height));
    Picture::Ready {
        handle: Handle::from_rgba(u32::from(width), u32::from(height), pixels),
        size: Size::new(f32::from(width), f32::from(height)),
    }
}

fn images_of(page: &Page, block: usize) -> Vec<(String, String)> {
    page.specs(block)
        .iter()
        .map(|spec| (spec.src.clone(), spec.alt.clone()))
        .collect()
}

fn block_bounds(page: &Page, index: usize) -> iced::Rectangle {
    let mut ui = Simulator::with_size(settings(), WINDOW, page.view());
    let id = page.container_id(index).cloned().expect("區塊有容器 Id");
    ui.find(id).expect("找得到區塊容器").bounds()
}

#[test]
fn markdown_images_become_single_placeholder_runs_with_alt() {
    let runs = paragraph_runs("前 ![插圖 *說明*](./a%20b.png \"標題\") 後");
    let images: Vec<_> = runs
        .iter()
        .filter(|run| matches!(run.mark, Mark::Image(_)))
        .collect();
    assert_eq!(images.len(), 1);
    assert_eq!(images[0].text, PLACEHOLDER);
    assert_eq!(text_of(&runs), format!("前 {PLACEHOLDER} 後"));
    let page = page("前 ![插圖 *說明*](./a%20b.png \"標題\") 後");
    assert_eq!(
        images_of(&page, 0),
        [("./a%20b.png".to_owned(), "插圖 說明".to_owned())]
    );
}

#[test]
fn reference_images_and_inline_img_tags_are_images() {
    let page =
        page("![甲][圖] 與 <img src=\"b.svg\" alt=\"乙\" width=\"20\">\n\n[圖]: <./c d.png>\n");
    assert_eq!(
        images_of(&page, 0),
        [
            ("./c d.png".to_owned(), "甲".to_owned()),
            ("b.svg".to_owned(), "乙".to_owned())
        ]
    );
    assert_eq!(page.specs(0)[1].width, Some(20.0));
}

#[test]
fn html_blocks_of_only_images_render_as_paragraphs() {
    let page = page(
        "<p align=\"center\">\n  <a href=\"b.md\"><img src=\"logo.png\" alt=\"標誌\"></a>\n</p>\n",
    );
    let Node::Paragraph(runs) = &page.nodes(0)[0] else {
        panic!("應為段落：{:?}", page.nodes(0));
    };
    let image = runs
        .iter()
        .find(|run| matches!(run.mark, Mark::Image(_)))
        .expect("有圖片");
    assert_eq!(image.link, Some(0));
    assert_eq!(page.links(0), ["b.md"]);
    let other = super::page("<div>\n<b>粗</b><img src=\"a.png\">\n</div>\n");
    assert!(matches!(other.nodes(0)[0], Node::Raw(_)));
}

#[test]
fn pictures_follow_the_page_theme_and_keep_text_and_size_of_the_image() {
    let picture = "<a href=\"b.md\">\n<picture>\n\
        <source media=\"(prefers-color-scheme: dark)\" srcset=\"dark.png 1x, big.png 2x\">\n\
        <img src=\"light.png\" alt=\"圖說\" width=\"40\">\n</picture>\n</a>";
    let nested = picture.replace('\n', "\n  ");
    let mut page = page(&format!("{picture}\n\n- 項目\n\n  {nested}\n"));
    for (dark, src) in [
        (false, "light.png"),
        (true, "dark.png"),
        (false, "light.png"),
    ] {
        page.set_theme(&crate::theme::theme(dark));
        for block in 0..2 {
            assert_eq!(
                images_of(&page, block),
                [(src.to_owned(), "圖說".to_owned())]
            );
            assert_eq!(page.specs(block)[0].width, Some(40.0));
            assert_eq!(page.links(block), ["b.md"]);
        }
        let Node::Paragraph(runs) = &page.nodes(0)[0] else {
            panic!("應為段落：{:?}", page.nodes(0));
        };
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].link, Some(0));
    }
}

#[test]
fn linked_images_keep_the_link() {
    let runs = paragraph_runs("[![徽章](badge.svg)](https://example.com)");
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].link, Some(0));
}

#[test]
fn copying_a_selection_with_images_gives_alt_text() {
    let mut page = page("甲 ![圖一](a.png) 乙 ![](b.png) 丙");
    let end = text_of(&paragraph_runs("甲 ![圖一](a.png) 乙 ![](b.png) 丙")).len();
    let spot = |offset| Spot {
        key: PieceKey { block: 0, piece: 0 },
        offset,
    };
    page.set_selection(Some(Selection {
        anchor: spot(0),
        focus: spot(end),
    }));
    assert_eq!(page.selected_text().as_deref(), Some("甲 圖一 乙  丙"));
    page.set_selection(Some(Selection {
        anchor: spot("甲 ".len() + 5),
        focus: spot("甲 ".len() + 10),
    }));
    assert_eq!(page.selected_text().as_deref(), Some("圖一"));
}

#[test]
fn page_search_never_matches_inside_images() {
    let mut page = page("0 ![0](zero.png) 0");
    page.set_marks(&["0".to_owned()], None);
    assert_eq!(page.mark_targets().len(), 2);
}

#[test]
fn ready_images_take_their_size_and_shrink_to_the_column() {
    let mut page = page("![小](small.png)\n\n![大](wide.png)\n\n文字");
    assert!(page.set_picture("small.png", solid(120, 80, [200, 30, 30, 255])));
    assert!(page.set_picture("wide.png", solid(3000, 1500, [30, 30, 200, 255])));
    let small = block_bounds(&page, 0);
    let wide = block_bounds(&page, 1);
    assert!((small.height - 80.0).abs() < 2.0, "小圖高度：{small:?}");
    assert!(
        wide.height > 380.0 && wide.height < 420.0,
        "大圖等比縮小：{wide:?}"
    );
}

#[test]
fn clicking_a_linked_image_follows_the_link() {
    let mut page = page("[![圖](a.png)](./b.md)");
    page.set_picture("a.png", solid(200, 100, [0, 0, 0, 255]));
    let mut ui = Simulator::with_size(settings(), WINDOW, page.view());
    let id = page.container_id(0).cloned().expect("區塊有容器 Id");
    let bounds = ui.find(id).expect("找得到區塊容器").bounds();
    ui.point_at(Point::new(bounds.x + 100.0, bounds.y + 50.0));
    let _ = ui.simulate(simulator::click());
    let messages: Vec<Message> = ui.into_messages().collect();
    assert_eq!(messages, [Message::LinkClicked("./b.md".to_owned())]);
}

#[test]
fn clicking_a_blocked_web_image_asks_to_load_it_even_inside_a_link() {
    let src = "https://example.com/a.png";
    let mut page = page(&format!("[![圖]({src})](./b.md)"));
    page.set_picture(src, Picture::Blocked);
    assert_eq!(page.blocked_count(), 1);
    let mut ui = Simulator::with_size(settings(), WINDOW, page.view());
    let id = page.container_id(0).cloned().expect("區塊有容器 Id");
    let bounds = ui.find(id).expect("找得到區塊容器").bounds();
    ui.point_at(Point::new(bounds.x + 10.0, bounds.y + bounds.height / 2.0));
    let _ = ui.simulate(simulator::click());
    let messages: Vec<Message> = ui.into_messages().collect();
    assert_eq!(messages, [Message::LoadImage(src.to_owned())]);
}

#[test]
fn images_scale_with_the_zoom_level() {
    let mut page = page("![小](small.png)\n\n文字");
    page.set_picture("small.png", solid(120, 80, [200, 30, 30, 255]));
    let mut ui = Simulator::with_size(settings(), WINDOW, page.view_at(Zoom::from_percent(200)));
    let id = page.container_id(0).cloned().expect("區塊有容器 Id");
    let bounds = ui.find(id).expect("找得到區塊容器").bounds();
    assert!((bounds.height - 160.0).abs() < 2.0, "放大兩倍：{bounds:?}");
}
fn drawn(page: &Page, cache: Cache) -> (Vec<u8>, Cache) {
    let size = Size::new(400.0, 300.0);
    let mut renderer = block_on(iced::Renderer::new(DEFAULT_FONT, Pixels(16.0), None))
        .expect("可建立無視窗渲染器");
    let mut ui = UserInterface::build(page.view(), size, cache, &mut renderer);
    let theme = crate::theme::theme(false);
    let style = Style {
        text_color: Color::BLACK,
    };
    ui.draw(&mut renderer, &theme, &style, Cursor::Unavailable);
    let cache = ui.into_cache();
    let pixels = renderer.screenshot(Size::new(400, 300), 1.0, Color::WHITE);
    (pixels, cache)
}

#[test]
fn captions_already_on_screen_change_language() {
    let mut page = page("![](missing.png)\n\n![b](loading.png)\n\n![c](https://example.com/c.png)");
    page.set_picture("missing.png", Picture::Failed(Failure::NotFound));
    page.set_picture("loading.png", Picture::Loading);
    page.set_picture("https://example.com/c.png", Picture::Blocked);
    let captions = || {
        ["missing.png", "loading.png", "https://example.com/c.png"].map(|src| {
            let media = Media {
                specs: &[ImageSpec {
                    src: src.to_owned(),
                    alt: String::new(),
                    width: None,
                    height: None,
                }],
                pictures: &page.pictures,
            };
            match media.shown(0) {
                Shown::Label(text) | Shown::Blocked(text) => text,
                other => panic!("應該顯示文字：{other:?}"),
            }
        })
    };
    assert_eq!(
        captions(),
        [
            "圖片（找不到檔案）",
            "圖片（載入中…）",
            "圖片（網路圖片，點一下載入）"
        ]
    );
    let _ = drawn(&page, Cache::new());
    let (chinese, cache) = drawn(&page, Cache::new());
    set_pseudo(true);
    assert!(captions().iter().all(|text| !text.contains(is_chinese)));
    let (switched, _) = drawn(&page, cache);
    let (fresh, _) = drawn(&page, Cache::new());
    set_pseudo(false);
    assert!(switched != chinese, "切換後畫面要改變");
    assert!(switched == fresh, "不能留下切換前的文字");
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app image_snapshots -- --ignored --nocapture"]
fn report_image_snapshots() {
    let source = "\
# 圖片

獨立成段：

![紅色方塊](red.png)

行內：文字 ![小](dot.png) 夾在中間 ![小](dot.png) 的圖示，還有 [![連結圖](red.png)](./b.md) 後面的文字。

寬圖縮到欄寬：

![寬圖](wide.png)

佔位：![找不到的圖](missing.png) 與 ![載入中](loading.png) 與 <img src=\"sized.png\" width=\"160\" height=\"60\"> 與 ![網路圖](https://example.com/web.png)

| 圖 | 說明 |
|---|---|
| ![表格](dot.png) | 表格裡的小圖 |
| ![表格大圖](red.png) | 表格裡的圖 |
";
    let dir = std::env::temp_dir().join("voile-snapshots").join("images");
    let _ = std::fs::remove_dir_all(&dir);
    for (name, theme) in [
        ("light", crate::theme::theme(false)),
        ("dark", crate::theme::theme(true)),
    ] {
        let mut page = Page::new(&Document::new(source), &theme);
        page.set_picture("red.png", solid(240, 120, [200, 40, 40, 255]));
        page.set_picture("dot.png", solid(16, 16, [40, 160, 40, 255]));
        page.set_picture("wide.png", solid(2000, 250, [40, 40, 200, 255]));
        page.set_picture("missing.png", Picture::Failed(Failure::NotFound));
        page.set_picture("loading.png", Picture::Loading);
        page.set_picture("sized.png", Picture::Loading);
        page.set_picture("https://example.com/web.png", Picture::Blocked);
        let mut ui = Simulator::with_size(settings(), (900.0, 1300.0), page.view());
        let snapshot = ui.snapshot(&theme).expect("可截圖");
        let path = dir.join(format!("images-{name}.png"));
        assert!(snapshot.matches_image(&path).expect("可寫入截圖"));
    }
    eprintln!("截圖：{}", dir.display());
}
