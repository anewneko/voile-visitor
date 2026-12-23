use std::path::PathBuf;

use iced_test::simulator::Simulator;

use super::harness::{Files, Harness};
use super::search::{settings, with_libraries};
use crate::browser::find::FindMessage;
use crate::browser::{Browser, Message};

const WINDOW: (f32, f32) = (1000.0, 700.0);
const REMOTE: &str = "首段文字\n\n![圖](http://127.0.0.1:1/x.png)\n";
const NOTE: &str =
    "這份文件有 1 張網路圖片沒有載入。載入時，圖片所在的伺服器會得知你的 IP 位址與開啟時間。";

fn gap_below_toolbar(browser: &Browser, label: &str) -> f32 {
    let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
    let address = ui.find(Browser::address_id()).expect("找得到網址列");
    let found = ui
        .find(label)
        .unwrap_or_else(|_| panic!("找得到「{label}」"));
    found.bounds().y - (address.bounds().y + address.bounds().height)
}

fn opened(files: &Files, path: PathBuf) -> Harness {
    with_libraries(files, &[path], &["books"])
}

#[test]
fn whatever_comes_first_keeps_a_gap_below_the_toolbar() {
    let files = Files::new();
    let tagged = files.write("books/a.md", REMOTE);
    let remote = files.write("外面/b.md", REMOTE);
    let plain = files.write("外面/c.md", "首段文字\n");
    let cases = [(tagged, "歸檔"), (remote, NOTE), (plain, "原始文字")];
    for (path, first) in cases {
        let harness = opened(&files, path);
        let gap = gap_below_toolbar(&harness.browser, first);
        assert!((12.0..60.0).contains(&gap), "{first}：{gap}");
    }
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app reading_top_snapshots -- --ignored --nocapture"]
fn reading_top_snapshots() {
    let dir = std::env::temp_dir()
        .join("voile-wpv-snapshots")
        .join("reading");
    let _ = std::fs::remove_dir_all(&dir);
    let files = Files::new();
    let cases = [
        ("tags", files.write("books/a.md", "首段文字\n\n第二段\n")),
        ("tags-images", files.write("books/b.md", REMOTE)),
        ("images", files.write("外面/c.md", REMOTE)),
        ("plain", files.write("外面/d.md", "首段文字\n\n第二段\n")),
    ];
    for (name, path) in cases {
        let mut harness = opened(&files, path);
        for find in [false, true] {
            if find {
                harness.send(Message::Find(FindMessage::Open));
            }
            let suffix = if find { "-find" } else { "" };
            let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
            let snapshot = ui.snapshot(&harness.browser.theme()).expect("可截圖");
            let file = dir.join(format!("{name}{suffix}.png"));
            assert!(snapshot.matches_image(file).expect("可寫入"));
        }
    }
    eprintln!("截圖：{}", dir.display());
}
