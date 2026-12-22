use std::fs;
use std::path::Path;

use iced_test::simulator::Simulator;

use super::harness::{Files, Harness};
use super::search::{settings, type_address, with_libraries};
use crate::browser::search::SearchMessage;
use crate::browser::{Browser, Message};

const WINDOW: (f32, f32) = (1000.0, 700.0);

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app search_snapshots -- --ignored --nocapture"]
fn search_snapshots() {
    let dir = std::env::temp_dir().join("voile-wpb-snapshots");
    let _ = fs::remove_dir_all(&dir);
    let files = Files::new();
    files.write(
        "筆記/書庫設計.md",
        "---\ntags: [設計]\n---\n# 書庫設計\n\n## 索引\n\n### 全文索引\n\n\
         全文索引用 SQLite FTS5 的 trigram 分詞，和書庫索引放在同一個檔案，掃描時一起更新。\
         兩個字的詞也找得到，例如「索引」。\n\n\
         ```rust\nlet index = Index::open(&file)?;\n```\n\n- 索引的是 Markdown 原文\n- 命中位置是位元組偏移\n",
    );
    files.write(
        "筆記/日誌/2026-12-11.md",
        "# 工作日誌\n\n今天比較了 tantivy 與 FTS5 兩種索引方式，最後選 FTS5。\n",
    );
    files.write(
        "專案文件/README.md",
        "# voile-visitor\n\nMarkdown 瀏覽器。書庫會在背景建立索引，網址列可以直接搜尋。\n",
    );
    let mut harness = with_libraries(&files, &[], &["筆記", "專案文件"]);
    type_address(&mut harness, "索引");
    snap(&mut harness, &dir, "search");
    let index = {
        let page = harness.browser.search_page().unwrap();
        let hits = &page.results.as_ref().unwrap().hits;
        hits.iter()
            .position(|hit| hit.document.relative == "書庫設計.md")
            .unwrap()
    };
    harness.send(Message::Search(SearchMessage::Pick {
        index,
        background: false,
    }));
    harness.browser.status = None;
    snap(&mut harness, &dir, "marked");
    eprintln!("截圖：{}", dir.display());
}

pub(super) fn snap(harness: &mut Harness, dir: &Path, name: &str) {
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
