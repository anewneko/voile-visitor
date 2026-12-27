use std::fs;
use std::time::{Duration, Instant};

use voile_core::bookmarks::BookmarkStore;
use voile_core::document::Document;

use super::harness::{Files, Harness};
use super::links::{in_library, index_changed};
use crate::browser::Message;
use crate::browser::bookmarks::{BookmarkMessage, Bookmarks, Pane};
use crate::browser::watching::Event;
use crate::render::Page;

const SHOWCASE: &str = include_str!("../../../tests/fixtures/showcase.md");
const ROUNDS: usize = 40;

fn report(name: &str, mut taken: Vec<Duration>) {
    taken.sort();
    println!(
        "{name}：中位數 {:?}，最大 {:?}",
        taken[taken.len() / 2],
        taken[taken.len() - 1]
    );
}

fn longest(harness: &mut Harness, message: Message) -> Duration {
    harness.longest = Duration::ZERO;
    harness.send(message);
    harness.longest
}

fn full(files: &Files, times: usize) -> Harness {
    let path = files.write("a.md", &SHOWCASE.repeat(times));
    let mut harness = Harness::with_stores(
        &[path],
        &files.path("config/drafts"),
        Some(&files.path("config/session.json")),
    );
    harness.browser.bookmarks = Bookmarks::open(BookmarkStore::new(files.path("config")));
    harness.rebuild();
    harness
}

#[test]
#[ignore = "量測效能：cargo test --release -p voile-app disk_perf -- --ignored --nocapture --test-threads 1"]
fn disk_perf_longest_update_of_each_action() {
    for times in [1, 30] {
        let files = Files::new();
        let mut harness = full(&files, times);
        let size = harness.loaded().document.source().len() / 1024;
        println!("== 文件 {size} KB，每個動作中最久的一次 update");
        let (mut typing, mut saving, mut echo) = (Vec::new(), Vec::new(), Vec::new());
        for _ in 0..ROUNDS {
            harness.longest = Duration::ZERO;
            harness.type_at_start(0, "改");
            typing.push(harness.longest);
            saving.push(longest(&mut harness, Message::Save));
            let changed = Event::Changed(vec![files.path("a.md")]);
            echo.push(longest(&mut harness, Message::Watch(changed)));
        }
        report("打字（含寫草稿、session）", typing);
        report("存檔", saving);
        report("存檔後的監看事件", echo);
        let mut opening = Vec::new();
        for round in 0..ROUNDS {
            let path = files.write(&format!("o{round}.md"), &SHOWCASE.repeat(times));
            opening.push(longest(&mut harness, Message::FilesChosen(vec![path])));
            harness.send(Message::CloseActiveTab);
        }
        report("開檔（含閱讀紀錄）", opening);
    }
}

#[test]
#[ignore = "量測效能：cargo test --release -p voile-app disk_perf -- --ignored --nocapture --test-threads 1"]
fn disk_perf_parts_of_opening() {
    let theme = Harness::new(&[]).view_theme();
    let start = Instant::now();
    let _ = Page::new(&Document::new("```rust\nfn main() {}\n```\n"), &theme);
    println!("第一次語法上色（含載入語法表）：{:?}", start.elapsed());
    for times in [1, 10, 30, 100] {
        let files = Files::new();
        let path = files.write("a.md", &SHOWCASE.repeat(times));
        let (mut read, mut parse, mut page) = (Vec::new(), Vec::new(), Vec::new());
        for _ in 0..10 {
            let start = Instant::now();
            let text = fs::read_to_string(&path).unwrap();
            read.push(start.elapsed());
            let start = Instant::now();
            let document = Document::new(text);
            parse.push(start.elapsed());
            let start = Instant::now();
            let _ = Page::new(&document, &theme);
            page.push(start.elapsed());
        }
        println!("== 文件 {} KB", SHOWCASE.len() * times / 1024);
        report("讀檔", read);
        report("切分區塊", parse);
        report("建立頁面（解析、上色）", page);
    }
}

#[test]
#[ignore = "量測效能：cargo test --release -p voile-app disk_perf -- --ignored --nocapture --test-threads 1"]
fn disk_perf_library_and_dialog() {
    let files = Files::new();
    let path = files.write("books/a.md", SHOWCASE);
    let mut harness = in_library(&files, &[path]);
    let moves = (0..ROUNDS)
        .map(|_| {
            harness.longest = Duration::ZERO;
            index_changed(&mut harness);
            harness.longest
        })
        .collect();
    report("索引更新後（含移動紀錄）", moves);
    harness.browser.bookmarks = Bookmarks::open(BookmarkStore::new(files.path("marks")));
    for index in 0..500 {
        let path = files.write(&format!("many/{index}.md"), "# 標題\n");
        harness.send(Message::FilesChosen(vec![path]));
        harness.send(Message::CloseActiveTab);
    }
    let visits = harness.browser.bookmarks.visits.entries().len();
    let dialog = (0..ROUNDS)
        .map(|_| {
            let message = Message::Bookmarks(BookmarkMessage::Show(Pane::Visits));
            longest(&mut harness, message)
        })
        .collect();
    report(&format!("閱讀紀錄彈窗檢查 {visits} 個檔案"), dialog);
}
