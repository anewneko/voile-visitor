use std::fs;
use std::path::Path;

use iced::widget::{column, container, row, text};
use iced::{Element, Fill, Point, Size};
use iced_test::simulator::Simulator;

use super::button_snapshots::{Shot, draw};
use super::harness::{Files, Harness};
use super::search::settings;
use super::split::split;
use crate::browser::Message;
use crate::browser::find::FindMessage;
use crate::browser::lock::{MODES, PREVIEW};
use crate::browser::sidebar::SidebarMessage;
use crate::browser::split::SplitMessage;
use crate::editor::{self, Whole, WholeFace};
use crate::theme::{self, Look};

const NOTE: &str = "---\ntags: [設計, rust]\n---\n# 書庫設計\n\n全文索引用 **SQLite FTS5**，見[工作日誌](日誌.md)，密碼是 >!海苔!<。\n\n\
     ## 索引\n\n| 欄位 | 說明 |\n|------|------|\n| path | 相對於書庫根目錄的路徑 |\n| hash | 內容雜湊 |\n\n\
     ```rust\nlet index = Index::open(&file)?;\n```\n\n- [ ] 比較兩種分詞\n- [x] 寫測試\n";
const LOOKS: [(&str, Look); 2] = [("a", Look::Joined), ("b", Look::Marked)];

fn sheet<'a>(look: Look, hovered: usize) -> Element<'a, Message> {
    let states = MODES.map(|(name, _)| name);
    let mut lines = column![].spacing(20);
    for (index, name) in states.iter().enumerate() {
        lines = lines.push(
            row![
                text(format!("目前：{name}")).size(13).width(110),
                theme::segments(MODES, index, look)
            ]
            .spacing(10),
        );
    }
    let hint = format!("滑過「{}」", states[hovered]);
    lines = lines.push(
        row![
            text(hint).size(13).width(110),
            theme::segments(MODES, 0, look)
        ]
        .spacing(10),
    );
    container(lines)
        .padding(20)
        .width(Fill)
        .height(Fill)
        .style(theme::style::reading)
        .into()
}

fn shoot(harness: &mut Harness, dir: &Path, name: &str, size: Size, dark: bool, scale: f32) {
    harness.browser.status = None;
    let theme = if dark { "dark" } else { "light" };
    let shot = Shot {
        dark,
        scale,
        size,
        cursor: None,
        pressed: false,
        file: dir.join(format!("{name}-{theme}.png")),
    };
    draw(harness.browser.view(), &shot);
}

fn scenes(dir: &Path, key: &str, look: Look, dark: bool) {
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
    for (index, mode) in ["edit", "lock", "source"].into_iter().enumerate() {
        PREVIEW.set(Some(look));
        if index > 0 {
            harness.send(Message::ToggleLock);
        }
        if index == 2 {
            harness.send(Message::Editor(editor::Message::OpenWhole(Whole {
                face: WholeFace::Mixed,
                ..Whole::default()
            })));
        }
        shoot(
            &mut harness,
            dir,
            &format!("{key}-app-{mode}"),
            normal,
            dark,
            1.0,
        );
    }
    if harness.browser.sidebar.is_shown() {
        harness.send(Message::Sidebar(SidebarMessage::Toggle));
    }
    harness.send(split(SplitMessage::Toggle));
    let narrow = Size::new(648.0, 560.0);
    shoot(
        &mut harness,
        dir,
        &format!("{key}-split-320"),
        narrow,
        dark,
        1.5,
    );
    harness.send(split(SplitMessage::Switch));
    harness.send(Message::Find(FindMessage::Open));
    let name = format!("{key}-split-320-find");
    shoot(&mut harness, dir, &name, narrow, dark, 1.5);
    PREVIEW.set(None);
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test --release -p voile-app whole_snapshots -- --ignored --nocapture"]
fn whole_snapshots() {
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
        for (key, look) in LOOKS {
            let theme = if dark { "dark" } else { "light" };
            let shot = Shot {
                dark,
                scale: 2.0,
                size: Size::new(420.0, 200.0),
                cursor: Some(Point::new(if key == "a" { 270.0 } else { 330.0 }, 162.0)),
                pressed: false,
                file: dir.join(format!("{key}-states-{theme}.png")),
            };
            draw(sheet(look, 2), &shot);
            scenes(&dir, key, look, dark);
        }
    }
    eprintln!("截圖：{}", dir.display());
}
