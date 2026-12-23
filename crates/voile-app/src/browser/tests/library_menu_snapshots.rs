use std::fs;

use iced::{Event, Point, mouse};
use iced_test::simulator::Simulator;

use super::harness::{Files, Harness};
use super::search::{library_id, settings, with_libraries};
use super::tree_menu::refresh;
use crate::browser::Message;
use crate::browser::library::LibraryMessage;
use crate::browser::search::SearchMessage;
use crate::browser::sidebar::SidebarMessage;
use crate::browser::sidebar::context::{TreeMenuMessage, TreeTarget};

const SIZE: (f32, f32) = (1000.0, 700.0);

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app library_menu_snapshots -- --ignored --nocapture"]
fn library_menu_snapshots() {
    let dir = std::env::temp_dir().join("voile-wpag-snapshots");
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
    let open = |harness: &mut Harness, target: TreeTarget, at: Point| {
        let menu = |message| Message::Sidebar(SidebarMessage::Menu(message));
        harness.send(menu(TreeMenuMessage::Pointed(at)));
        harness.send(menu(TreeMenuMessage::Open(target)));
    };
    let files = Files::new();
    let note = files.write("我的書庫/讀書筆記.md", "# 讀書筆記\n\n今天讀了索引。\n");
    files.write("我的書庫/筆記/安裝指南.md", "# 安裝指南\n");
    files.write("工作文件/會議紀錄.md", "# 會議紀錄\n");
    let mut harness = with_libraries(&files, &[note], &["我的書庫", "工作文件"]);
    let id = library_id(&harness, "我的書庫");
    let shelf = Point::new(90.0, 140.0);
    open(&mut harness, TreeTarget::Shelf(id.clone()), shelf);
    snap(&mut harness, "unlisted-menu", None);
    refresh(&mut harness);
    open(&mut harness, TreeTarget::Shelf(id.clone()), shelf);
    snap(&mut harness, "library-menu", Some(Point::new(150.0, 245.0)));
    open(&mut harness, TreeTarget::Blank, Point::new(90.0, 450.0));
    snap(&mut harness, "blank-menu", None);
    harness.send(Message::Escape);
    harness.send(Message::Library(LibraryMessage::AskRemove(id.clone())));
    snap(&mut harness, "remove-dialog", None);
    harness.send(Message::Escape);
    harness.send(Message::Search(SearchMessage::Input("索引".to_owned())));
    harness.send(Message::Search(SearchMessage::Submit));
    harness.send(Message::Search(SearchMessage::ShowIn(id)));
    snap(&mut harness, "search-dialog", None);
    eprintln!("截圖在 {}", dir.display());
}
