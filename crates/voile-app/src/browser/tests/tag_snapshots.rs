use std::fs;
use std::path::Path;

use iced_test::simulator::Simulator;

use super::harness::{Files, Harness};
use super::search::{settings, with_libraries};
use crate::browser::library::{LibraryMessage, Status};
use crate::browser::search::SearchMessage;
use crate::browser::tagging::TagMessage;
use crate::browser::{Browser, Message};

const WINDOW: (f32, f32) = (1000.0, 700.0);

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app tag_snapshots -- --ignored --nocapture"]
fn tag_snapshots() {
    let dir = std::env::temp_dir().join("voile-wpc-snapshots");
    let _ = fs::remove_dir_all(&dir);
    let files = Files::new();
    let design = files.write(
        "筆記/書庫設計.md",
        "---\ntags: [設計, rust/iced, 索引]\narchived: true\n---\n# 書庫設計\n\n全文索引用 SQLite FTS5。\n",
    );
    files.write(
        "筆記/日誌.md",
        "---\ntags: [日誌, Rust]\n---\n# 工作日誌\n\n今天比較了索引方式。\n",
    );
    files.write("筆記/待辦.md", "---\ntags: [待辦, 設計]\n---\n# 待辦\n");
    let mut harness = with_libraries(&files, &[design], &["筆記"]);
    let task = harness.browser.refresh_tags();
    harness.drive(task);
    harness.send(Message::Tagging(TagMessage::Input("新標籤".to_owned())));
    snap(&mut harness, &dir, "document");

    harness.send(Message::Tagging(TagMessage::Filter("設計".to_owned())));
    harness.send(Message::Search(SearchMessage::IncludeArchived(true)));
    snap(&mut harness, &dir, "search");

    harness.send(Message::Library(LibraryMessage::Open));
    let id = harness.browser.libraries.entries()[0].id().clone();
    let ready = Status::Ready {
        count: 3,
        archived: 1,
        rebuilt: false,
    };
    harness.send(Message::Library(LibraryMessage::Worker(id, ready)));
    harness.browser.status = None;
    snap(&mut harness, &dir, "library");
    eprintln!("截圖：{}", dir.display());
}

fn snap(harness: &mut Harness, dir: &Path, name: &str) {
    for dark in [false, true] {
        if harness.browser.dark != dark {
            harness.send(Message::ToggleTheme);
        }
        let browser: &Browser = &harness.browser;
        let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
        let snapshot = ui.snapshot(&browser.theme()).expect("可截圖");
        let theme = if dark { "dark" } else { "light" };
        let file = dir.join(format!("{name}-{theme}.png"));
        assert!(snapshot.matches_image(file).expect("可寫入"));
    }
}
