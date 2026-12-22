use std::path::Path;

use iced_test::simulator::Simulator;

use super::harness::{Files, Harness};
use super::search::{settings, with_libraries};
use crate::browser::Message;
use crate::browser::find::FindMessage;
use crate::browser::menu::MenuMessage;
use crate::browser::settings::{Section, SettingsMessage};

const WINDOW: (f32, f32) = (1000.0, 700.0);

fn shoot(harness: &Harness, dir: &Path, name: &str) {
    let theme = harness.browser.theme();
    let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
    let snapshot = ui.snapshot(&theme).expect("可截圖");
    assert!(
        snapshot
            .matches_image(dir.join(format!("{name}.png")))
            .expect("可寫入")
    );
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app brand_snapshots -- --ignored --nocapture"]
fn brand_snapshots() {
    let dir = std::env::temp_dir().join("voile-wpk-snapshots");
    let _ = std::fs::remove_dir_all(&dir);
    let files = Files::new();
    files.write("books/讀書筆記.md", "# 讀書筆記\n");
    files.write("books/日記/十二月.md", "# 十二月\n");
    files.write("books/日記/十一月.md", "# 十一月\n");
    files.write("books/專案/設計.md", "# 設計\n");
    let sample = files.write(
        "books/專案/範例 文件.md",
        include_str!("../../../tests/fixtures/showcase.md"),
    );
    let mut harness = with_libraries(&files, std::slice::from_ref(&sample), &["books"]);
    let task = harness.browser.refresh_tree();
    harness.drive(task);
    harness.send(Message::DragEnded);
    for dark in [false, true] {
        let suffix = if dark { "dark" } else { "light" };
        if harness.browser.dark != dark {
            harness.send(Message::ToggleTheme);
        }
        shoot(&harness, &dir, &format!("sidebar-{suffix}"));
        harness.send(Message::Find(FindMessage::Open));
        harness.send(Message::Find(FindMessage::Changed("Markdown".to_owned())));
        shoot(&harness, &dir, &format!("find-{suffix}"));
        harness.send(Message::Find(FindMessage::Close));
        harness.send(Message::ToggleLock);
        shoot(&harness, &dir, &format!("locked-{suffix}"));
        harness.send(Message::ToggleLock);
        harness.send(Message::Menu(MenuMessage::Open));
        shoot(&harness, &dir, &format!("menu-{suffix}"));
        harness.send(Message::Menu(MenuMessage::Close));
        for section in Section::ALL {
            harness.send(Message::Settings(SettingsMessage::Open(section)));
            shoot(
                &harness,
                &dir,
                &format!("settings-{}-{suffix}", section.title()),
            );
        }
        harness.send(Message::CloseDialog);
    }
    let empty = Harness::new(&[]);
    shoot(&empty, &dir, "empty-sidebar-light");
    eprintln!("截圖：{}", dir.display());
}
