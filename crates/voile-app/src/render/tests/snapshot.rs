use iced::{Settings, Theme};
use iced_test::simulator::Simulator;
use voile_core::document::Document;

use crate::render::showcase::SAMPLE;
use crate::render::{DEFAULT_FONT, Page};

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app snapshot -- --ignored --nocapture"]
fn report_showcase_snapshots() {
    let dir = std::env::temp_dir().join("voile-wp2-snapshots");
    let _ = std::fs::remove_dir_all(&dir);
    let settings = Settings {
        default_font: DEFAULT_FONT,
        ..Settings::default()
    };
    for (name, theme) in [("light", Theme::Light), ("dark", Theme::Dark)] {
        let page = Page::new(&Document::new(SAMPLE), &theme);
        let mut ui = Simulator::with_size(settings.clone(), (1000.0, 4000.0), page.view());
        let snapshot = ui.snapshot(&theme).expect("可截圖");
        let path = dir.join(format!("showcase-{name}.png"));
        assert!(snapshot.matches_image(&path).expect("可寫入截圖"));
    }
    eprintln!("截圖：{}", dir.display());
}
