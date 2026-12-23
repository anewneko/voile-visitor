use std::fs;

use iced::widget::text;
use iced::{Element, Size};
use iced_test::simulator::Simulator;

use super::button_snapshots::{Shot, draw};
use super::harness::Files;
use super::search::settings;
use super::source_menu::{Kind, open, right_click, select_next};
use crate::browser::Message;

const NOTE: &str = "---\ntags: [設計]\n---\n# 書庫設計\n\n全文索引用 **SQLite FTS5**，每個書庫一個檔案。\n\n\
     - 比較兩種分詞\n- 寫測試\n\n| 欄位 | 說明 |\n|------|------|\n| path | 相對路徑 |\n";

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app source_menu_snapshots -- --ignored --nocapture"]
fn source_menu_snapshots() {
    let dir = std::env::var_os("VOILE_SNAPSHOTS")
        .map_or_else(|| std::env::temp_dir().join("voile-wpam"), Into::into);
    fs::create_dir_all(&dir).expect("可建立資料夾");
    let blank: Element<'_, Message> = text("").into();
    drop(Simulator::with_size(
        settings(),
        Size::new(100.0, 100.0),
        blank,
    ));
    let kinds = [
        ("source", Kind::Whole),
        ("paragraph", Kind::Block(2)),
        ("list", Kind::Block(3)),
    ];
    for (dark, theme) in [(false, "light"), (true, "dark")] {
        for (name, kind) in kinds {
            for select in [0, 4] {
                let files = Files::new();
                let mut harness = open(&files, NOTE, kind);
                if harness.browser.dark != dark {
                    harness.send(Message::ToggleTheme);
                }
                select_next(&mut harness, select);
                right_click(&mut harness, kind);
                harness.browser.status = None;
                let shot = Shot {
                    dark,
                    scale: 1.5,
                    size: Size::new(1000.0, 700.0),
                    cursor: None,
                    pressed: false,
                    file: dir.join(format!("{name}-{select}-{theme}.png")),
                };
                draw(harness.browser.view(), &shot);
            }
        }
    }
    eprintln!("截圖：{}", dir.display());
}
