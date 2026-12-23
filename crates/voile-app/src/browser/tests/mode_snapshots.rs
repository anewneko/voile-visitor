use std::fs;
use std::path::Path;

use iced::widget::text;
use iced::{Element, Point, Size};
use iced_test::simulator::Simulator;

use super::button_snapshots::{Shot, draw};
use super::harness::{Files, Harness};
use super::search::settings;
use super::split::split;
use crate::browser::Message;
use crate::browser::mode::Mode;
use crate::browser::sidebar::SidebarMessage;
use crate::browser::split::SplitMessage;

const NOTE: &str = "---\ntags: [設計, rust]\n---\n# 書庫設計\n\n全文索引用 **SQLite FTS5**，見[工作日誌](日誌.md)，密碼是 >!海苔!<。\n\n\
     ## 索引\n\n| 欄位 | 說明 |\n|------|------|\n| path | 相對於書庫根目錄的路徑 |\n| hash | 內容雜湊 |\n\n\
     ```rust\nlet index = Index::open(&file)?;\n```\n\n- [ ] 比較兩種分詞\n- [x] 寫測試\n";

fn shoot(harness: &mut Harness, dir: &Path, name: &str, size: Size, dark: bool) {
    harness.browser.status = None;
    let theme = if dark { "dark" } else { "light" };
    let shot = Shot {
        dark,
        scale: 1.5,
        size,
        cursor: Some(Point::new(size.width - 40.0, size.height - 60.0)),
        pressed: false,
        file: dir.join(format!("{name}-{theme}.png")),
    };
    draw(harness.browser.view(), &shot);
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test --release -p voile-app mode_snapshots -- --ignored --nocapture"]
fn mode_snapshots() {
    let dir = std::env::var_os("VOILE_SNAPSHOTS")
        .map_or_else(|| std::env::temp_dir().join("voile-wpak"), Into::into);
    fs::create_dir_all(&dir).expect("可建立資料夾");
    let blank: Element<'_, Message> = text("").into();
    drop(Simulator::with_size(
        settings(),
        Size::new(100.0, 100.0),
        blank,
    ));
    for dark in [false, true] {
        let files = Files::new();
        let paths = [
            files.write("書庫設計.md", NOTE),
            files.write("日誌.md", &NOTE.replace("書庫設計", "工作日誌")),
        ];
        let mut harness = Harness::new(&paths);
        if harness.browser.dark != dark {
            harness.send(Message::ToggleTheme);
        }
        let normal = Size::new(960.0, 660.0);
        for (name, mode) in [
            ("edit", Mode::Edit),
            ("lock", Mode::Locked),
            ("source", Mode::Source),
        ] {
            harness.send(Message::SetMode(mode));
            shoot(&mut harness, &dir, &format!("final-{name}"), normal, dark);
        }
        if harness.browser.sidebar.is_shown() {
            harness.send(Message::Sidebar(SidebarMessage::Toggle));
        }
        harness.send(split(SplitMessage::Toggle));
        let narrow = Size::new(760.0, 560.0);
        shoot(&mut harness, &dir, "final-split", narrow, dark);
    }
    eprintln!("截圖：{}", dir.display());
}
