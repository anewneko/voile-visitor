use std::fs;

use iced::{Event, Point, mouse};
use iced_test::simulator::Simulator;

use super::create::{ask, type_text};
use super::harness::{Files, Harness};
use super::search::{settings, with_libraries};
use crate::browser::Message;
use crate::browser::create::{CreateMessage, NewKind};
use crate::browser::sidebar::SidebarMessage;
use crate::browser::sidebar::context::{TreeMenuMessage, TreeTarget};

const SIZE: (f32, f32) = (1000.0, 700.0);

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app create_snapshots -- --ignored --nocapture"]
fn create_snapshots() {
    let dir = std::env::temp_dir().join("voile-wpaf-snapshots");
    let _ = fs::remove_dir_all(&dir);
    let snap = |harness: &mut Harness, name: &str, at: Option<Point>| {
        for dark in [false, true] {
            if harness.browser.dark != dark {
                harness.send(Message::ToggleTheme);
            }
            let mut ui = Simulator::with_size(settings(), SIZE, harness.browser.view());
            if let Some(at) = at {
                ui.point_at(at);
                let _ = ui.simulate([Event::Mouse(mouse::Event::CursorMoved { position: at })]);
            }
            let snapshot = ui.snapshot(&harness.browser.theme()).expect("可截圖");
            let theme = if dark { "dark" } else { "light" };
            let file = dir.join(format!("{name}-{theme}.png"));
            assert!(snapshot.matches_image(file).expect("可寫入"));
        }
    };
    let files = Files::new();
    files.write("我的書庫/讀書筆記.md", "# 讀書筆記\n");
    files.write("我的書庫/筆記/安裝指南.md", "# 安裝指南\n");
    let mut harness = with_libraries(&files, &[], &["我的書庫"]);
    let folder = files.path("我的書庫/筆記");
    ask(&mut harness, NewKind::Folder, folder.clone());
    type_text(&mut harness, "草稿");
    snap(&mut harness, "folder-dialog", None);
    harness.send(Message::Create(CreateMessage::Submit));
    let button = {
        let mut ui = Simulator::with_size(settings(), SIZE, harness.browser.view());
        ui.find("新增檔案…").expect("有按鈕").bounds().center()
    };
    snap(&mut harness, "welcome", Some(button));
    let menu = |message| Message::Sidebar(SidebarMessage::Menu(message));
    harness.send(menu(TreeMenuMessage::Pointed(Point::new(120.0, 210.0))));
    harness.send(menu(TreeMenuMessage::Open(TreeTarget::Folder(
        folder.join("草稿"),
    ))));
    snap(&mut harness, "tree-menu", Some(Point::new(150.0, 230.0)));
    harness.send(menu(TreeMenuMessage::Close));
    ask(&mut harness, NewKind::Document, folder.join("草稿"));
    type_text(&mut harness, "想法?");
    harness.send(Message::Create(CreateMessage::Submit));
    snap(&mut harness, "document-problem", None);
    harness.send(Message::Create(CreateMessage::Name("想法".to_owned())));
    harness.send(Message::Create(CreateMessage::Submit));
    snap(&mut harness, "editing", None);
    eprintln!("截圖在 {}", dir.display());
}
