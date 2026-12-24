use std::path::PathBuf;

use iced::widget::container;
use iced::{Point, Rectangle, Settings, Theme};
use iced_test::simulator::Simulator;

use super::page;
use crate::render::{DEFAULT_FONT, Page, PieceKey, Zoom};

const WINDOW: (f32, f32) = (600.0, 260.0);
const LONG_FIRST_LINE: &str = "\
```text
這是很長的第一行，一路寫到程式碼區塊的右邊緣，看看按鈕蓋在文字上是否還看得清楚 abcdefghijklmnop
第二行
```

```
單行
```
";

fn settings() -> Settings {
    Settings {
        default_font: DEFAULT_FONT,
        fonts: crate::render::bundled_fonts(),
        ..Settings::default()
    }
}

fn bounds(page: &Page, index: usize, zoom: Zoom) -> Rectangle {
    let mut ui = Simulator::with_size(settings(), WINDOW, page.view_at(zoom));
    let id = page.container_id(index).cloned().expect("區塊有容器 Id");
    ui.find(id).expect("找得到區塊容器").bounds()
}

fn snapshot_matches(page: &Page, theme: &Theme, pointer: Point, path: &PathBuf) -> bool {
    let reading = container(page.view()).style(crate::theme::style::reading);
    let mut ui = Simulator::with_size(settings(), WINDOW, reading);
    ui.point_at(pointer);
    ui.snapshot(theme)
        .expect("可截圖")
        .matches_image(path)
        .expect("可寫入截圖")
}

#[test]
fn the_button_appears_only_while_the_pointer_is_over_its_block() {
    let theme = crate::theme::theme(false);
    let page = page("```\n程式\n```\n\n段落\n");
    let dir = std::env::temp_dir().join(format!("voile-copy-button-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("idle.png");
    let code = bounds(&page, 0, Zoom::DEFAULT);
    let away = Point::new(2.0, WINDOW.1 - 2.0);

    assert!(snapshot_matches(&page, &theme, away, &path));
    assert!(!snapshot_matches(&page, &theme, code.center(), &path));
    assert!(snapshot_matches(&page, &theme, away, &path));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_button_does_not_change_the_height_of_the_block() {
    for percent in [50, 100, 200] {
        let zoom = Zoom::from_percent(percent);
        let page = page("```\n一\n二\n```\n");
        let expected = zoom.scale(2.0 * 12.0) + 2.0 * zoom.scale(14.0) * 1.45;
        let height = bounds(&page, 0, zoom).height;
        assert!((height - expected).abs() < 1.0, "{percent}: {height}");
    }
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app copy_button -- --ignored --nocapture"]
fn report_copy_button_snapshots() {
    let base = std::env::var_os("VOILE_SNAPSHOT_DIR").map_or_else(
        || std::env::temp_dir().join("voile-snapshots"),
        PathBuf::from,
    );
    let dir = base.join("copy-button");
    let _ = std::fs::remove_dir_all(&dir);
    for (name, theme) in [
        ("light", crate::theme::theme(false)),
        ("dark", crate::theme::theme(true)),
    ] {
        let mut page = page(LONG_FIRST_LINE);
        page.set_theme(&theme);
        let wide = bounds(&page, 0, Zoom::DEFAULT);
        let single = bounds(&page, 1, Zoom::DEFAULT);
        let button = |block: Rectangle| Point::new(block.x + block.width - 20.0, block.y + 20.0);
        let shot = |page: &Page, pointer, file: &str| {
            let path = dir.join(format!("{file}-{name}.png"));
            assert!(snapshot_matches(page, &theme, pointer, &path));
        };
        shot(&page, wide.center(), "long-first-line");
        shot(&page, button(wide), "button-hovered");
        shot(&page, single.center(), "single-line");
        page.set_copied(Some(PieceKey { block: 0, piece: 0 }));
        shot(&page, wide.center(), "checked");
    }
    eprintln!("截圖：{}", dir.display());
}
