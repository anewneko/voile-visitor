use std::fmt::Write;
use std::fs;
use std::path::Path;

use iced_test::simulator::Simulator;

use super::harness::{Files, Harness};
use super::search::{index, settings, with_libraries};
use crate::browser::library::{LibraryMessage, Status};
use crate::browser::search::SearchMessage;
use crate::browser::split::SplitMessage;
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
    snap(&mut harness, &dir, "document");
    harness.send(Message::Tagging(TagMessage::Open));
    snap(&mut harness, &dir, "picker");
    harness.send(Message::Tagging(TagMessage::Step { forward: true }));
    harness.send(Message::Tagging(TagMessage::Step { forward: true }));
    snap(&mut harness, &dir, "picker-chosen");
    harness.send(Message::Tagging(TagMessage::Input("RUS".to_owned())));
    snap(&mut harness, &dir, "picker-filter");
    let several = "rust 新標籤、「科幻 小說」 一個名字很長很長的標籤用來看換行";
    harness.send(Message::Tagging(TagMessage::Input(several.to_owned())));
    snap(&mut harness, &dir, "picker-several");
    harness.send(Message::Tagging(TagMessage::Close));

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

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app tag_bar_snapshots -- --ignored --nocapture"]
fn tag_bar_snapshots() {
    let dir = std::env::temp_dir().join("voile-wpal-snapshots");
    let _ = fs::remove_dir_all(&dir);
    let files = Files::new();
    let plain = files.write("筆記/空白.md", "# 沒有標籤\n\n內文。\n");
    let mut harness = with_libraries(&files, std::slice::from_ref(&plain), &["筆記"]);
    snap(&mut harness, &dir, "none");
    harness.send(Message::Tagging(TagMessage::Open));
    snap(&mut harness, &dir, "none-picker");
    harness.send(Message::Tagging(TagMessage::Close));

    let mut many = String::new();
    for index in 0..24 {
        write!(many, "標籤{index:02}, ").expect("可寫入字串");
    }
    let wrapped = files.write(
        "筆記/很多.md",
        &format!("---\ntags: [{many}一個名字特別長特別長特別長特別長特別長特別長的標籤]\n---\n# 很多標籤\n\n內文。\n"),
    );
    index(&harness);
    let task = harness.browser.refresh_tags();
    harness.drive(task);
    harness.send(Message::FilesChosen(vec![wrapped]));
    harness.browser.status = None;
    snap(&mut harness, &dir, "wrapped");
    harness.send(Message::Tagging(TagMessage::Open));
    snap(&mut harness, &dir, "wrapped-picker");
    harness.send(Message::Split(SplitMessage::Toggle));
    snap(&mut harness, &dir, "split");
    harness.send(Message::Tagging(TagMessage::Open));
    snap(&mut harness, &dir, "split-picker");
    harness.send(Message::Split(SplitMessage::Switch));
    harness.send(Message::Tagging(TagMessage::Open));
    snap(&mut harness, &dir, "split-picker-other");
    harness.send(Message::Tagging(TagMessage::Close));

    harness.type_at_start(1, "改");
    harness.send(Message::CloseActiveTab);
    snap(&mut harness, &dir, "card");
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
