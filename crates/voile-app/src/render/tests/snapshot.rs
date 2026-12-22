use std::path::PathBuf;

use iced::Settings;
use iced_test::simulator::Simulator;
use voile_core::document::Document;

use crate::render::tests::SAMPLE;
use crate::render::{DEFAULT_FONT, Page, Zoom};

const EMPHASIS_SAMPLE: &str = "\
# 中文強調對照

內文：這是一般的中文內文，夾著 plain English text。

粗體：這是**粗體的中文**，英文 **bold** 也是粗體。

強調：這是*強調的中文*，英文 *italic* 維持斜體。

粗斜：這是***粗斜的中文***，英文 ***bold italic*** 維持粗斜體。

連結：[一般連結](./a.md)、[*連結中的強調*](./b.md)、[**連結中的粗體**](./c.md)。

混排：*強調裡的 English 與中文*，**粗體裡的*強調*與 *italic* 文字**。

- 清單中的*強調*與**粗體**

> 引言中的*強調文字*與一般文字

| 表頭*強調* | 一般表頭 |
|---|---|
| 儲存格*強調* | 儲存格**粗體** |
";

fn snapshot_dir(name: &str) -> PathBuf {
    let base = std::env::var_os("VOILE_SNAPSHOT_DIR").map_or_else(
        || std::env::temp_dir().join("voile-snapshots"),
        PathBuf::from,
    );
    let dir = base.join(name);
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn write_snapshots(name: &str, source: &str, size: (f32, f32), zoom: Zoom) {
    let dir = snapshot_dir(name);
    let settings = Settings {
        default_font: DEFAULT_FONT,
        fonts: crate::render::bundled_fonts(),
        ..Settings::default()
    };
    for (theme_name, theme) in [
        ("light", crate::theme::theme(false)),
        ("dark", crate::theme::theme(true)),
    ] {
        let page = Page::new(&Document::new(source), &theme);
        let mut ui = Simulator::with_size(settings.clone(), size, page.view_at(zoom));
        let snapshot = ui.snapshot(&theme).expect("可截圖");
        let path = dir.join(format!("{name}-{theme_name}.png"));
        assert!(snapshot.matches_image(&path).expect("可寫入截圖"));
    }
    eprintln!("截圖：{}", dir.display());
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app snapshot -- --ignored --nocapture"]
fn report_showcase_snapshots() {
    write_snapshots("showcase", SAMPLE, (1000.0, 4000.0), Zoom::DEFAULT);
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app snapshot -- --ignored --nocapture"]
fn report_emphasis_snapshots() {
    write_snapshots("emphasis", EMPHASIS_SAMPLE, (800.0, 760.0), Zoom::DEFAULT);
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app snapshot -- --ignored --nocapture"]
fn report_zoomed_showcase_snapshots() {
    write_snapshots(
        "showcase-150",
        SAMPLE,
        (1400.0, 4000.0),
        Zoom::from_percent(150),
    );
}
