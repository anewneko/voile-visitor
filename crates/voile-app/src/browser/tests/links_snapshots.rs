use std::fs;
use std::path::Path;

use iced::Settings;
use iced_test::simulator::Simulator;

use super::harness::{Files, Harness};
use super::links::{in_library, index_changed};
use crate::browser::library::LibraryMessage;
use crate::browser::links::{LinkMessage, RelocateMessage};
use crate::browser::{Browser, Message};
use crate::render::DEFAULT_FONT;

const WINDOW: (f32, f32) = (1000.0, 700.0);

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app links_snapshots -- --ignored --nocapture"]
fn links_snapshots() {
    let dir = std::env::temp_dir().join("voile-wpd-snapshots");
    let _ = fs::remove_dir_all(&dir);
    let files = Files::new();
    let target = files.write(
        "books/安裝指南.md",
        "# 安裝指南\n\n先看[概要](概要.md)，再看[舊的說明](舊說明.md)與\
         [不存在的章節](概要.md#沒有這節)。\n\n## 步驟\n\n照順序做。\n",
    );
    files.write(
        "books/概要.md",
        "# 概要\n\n請見[安裝指南](安裝指南.md#步驟)。\n",
    );
    files.write(
        "books/筆記/待辦.md",
        "---\ntitle: 本週待辦\n---\n\n- [安裝](../安裝指南.md)\n- [再看一次](../安裝指南.md)\n",
    );
    let mut harness = in_library(&files, &[target]);
    harness.browser.status = None;
    snap(&mut harness, &dir, "document");
    harness.send(Message::Links(LinkMessage::ToggleBacklinks));
    snap(&mut harness, &dir, "collapsed");
    harness.send(Message::Links(LinkMessage::ToggleBacklinks));
    let tab = harness.active().id;
    let from = harness.active_path();
    harness.send(Message::Links(LinkMessage::Relocate(
        RelocateMessage::Chosen {
            tab,
            from,
            to: Some(files.path("books/指南/安裝.md")),
        },
    )));
    snap(&mut harness, &dir, "move");
    harness.send(Message::Library(LibraryMessage::Open));
    let id = index_changed(&mut harness);
    harness.send(Message::Links(LinkMessage::ToggleBroken(id)));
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
        let settings = Settings {
            default_font: DEFAULT_FONT,
            fonts: crate::render::bundled_fonts(),
            ..Settings::default()
        };
        let mut ui = Simulator::with_size(settings, WINDOW, browser.view());
        let snapshot = ui.snapshot(&browser.theme()).expect("可截圖");
        let theme = if dark { "dark" } else { "light" };
        let file = dir.join(format!("{name}-{theme}.png"));
        assert!(snapshot.matches_image(file).expect("可寫入"));
    }
}
