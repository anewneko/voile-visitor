use std::fs;

use iced::Point;
use iced_test::simulator::Simulator;

use super::harness::Harness;
use super::search::settings;
use super::tree_rename::{library, rename};
use crate::browser::Message;
use crate::browser::delete::DeleteMessage;
use crate::browser::rename::RenameMessage;
use crate::browser::sidebar::SidebarMessage;
use crate::browser::sidebar::chosen::TreeItem;
use crate::browser::sidebar::context::{TreeMenuMessage, TreeTarget};

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app tree_item_snapshots -- --ignored"]
fn tree_item_snapshots() {
    let dir = std::env::temp_dir().join("voile-wpaq-snapshots");
    let _ = fs::remove_dir_all(&dir);
    let snap = |harness: &mut Harness, name: &str| {
        for dark in [false, true] {
            if harness.browser.dark != dark {
                harness.send(Message::ToggleTheme);
            }
            let mut ui = Simulator::with_size(settings(), (1000.0, 560.0), harness.browser.view());
            let snapshot = ui.snapshot(&harness.browser.theme()).expect("可截圖");
            let theme = if dark { "dark" } else { "light" };
            let file = dir.join(format!("{name}-{theme}.png"));
            assert!(snapshot.matches_image(file).expect("可寫入"));
        }
    };
    let (files, mut harness) = library(&["books/a.md"]);
    let folder = files.path("books/notes");
    let sidebar = |message| Message::Sidebar(message);
    let menu = |message| sidebar(SidebarMessage::Menu(message));
    harness.send(sidebar(SidebarMessage::Choose(TreeItem::Folder(
        folder.clone(),
    ))));
    harness.send(menu(TreeMenuMessage::Pointed(Point::new(90.0, 170.0))));
    harness.send(menu(TreeMenuMessage::Open(TreeTarget::Folder(
        folder.clone(),
    ))));
    snap(&mut harness, "menu");
    harness.send(Message::Escape);
    let a = TreeItem::Document(files.path("books/a.md"));
    harness.send(sidebar(SidebarMessage::Choose(a.clone())));
    snap(&mut harness, "chosen");
    harness.send(rename(RenameMessage::Ask(a.clone())));
    harness.send(rename(RenameMessage::Name("b".to_owned())));
    harness.send(rename(RenameMessage::Submit));
    snap(&mut harness, "rename-problem");
    harness.send(rename(RenameMessage::Name("新名稱".to_owned())));
    harness.send(rename(RenameMessage::Submit));
    snap(&mut harness, "rename-confirm");
    harness.send(Message::Escape);
    harness.send(Message::Delete(DeleteMessage::Ask(a)));
    snap(&mut harness, "delete-document");
    harness.send(Message::Escape);
    let folder = TreeItem::Folder(folder);
    harness.send(Message::Delete(DeleteMessage::Ask(folder)));
    snap(&mut harness, "delete-folder");
}
