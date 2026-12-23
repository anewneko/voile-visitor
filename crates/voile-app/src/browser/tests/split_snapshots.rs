use std::fs;
use std::path::Path;

use iced::{Point, Size};
use iced_test::simulator::Simulator;

use super::harness::{Files, Harness};
use super::search::{settings, with_libraries};
use super::split::{shown, split};
use crate::browser::Message;
use crate::browser::find::FindMessage;
use crate::browser::organize::OrganizeMessage;
use crate::browser::split::SplitMessage;
use crate::browser::watching::Event;
use crate::conflict::Choice;
use crate::editor;

const NORMAL: Size = Size::new(1100.0, 760.0);
const SMALL: Size = Size::new(800.0, 640.0);

const DESIGN: &str = "---\ntags: [設計, rust]\n---\n# 書庫設計\n\n全文索引用 **SQLite FTS5**，見[工作日誌](日誌.md)與[不存在](x.md)。\n\n\
     ## 索引\n\n| 欄位 | 說明 |\n|------|------|\n| path | 相對於書庫根目錄的路徑 |\n| hash | 內容雜湊 |\n\n\
     ```rust\nlet index = Index::open(&file)?;\n```\n\n- [ ] 比較兩種分詞\n- [x] 寫測試\n";
const DIARY: &str = "# 工作日誌\n\n![圖](http://127.0.0.1:1/x.png)\n\n今天比較了索引方式，最後選 FTS5。\n\n\
     ## 待辦\n\n寫索引的測試，再看一次[書庫設計](書庫設計.md)。\n";

fn snap(harness: &mut Harness, dir: &Path, name: &str, size: Size) {
    for dark in [false, true] {
        if harness.browser.dark != dark {
            harness.send(Message::ToggleTheme);
        }
        let mut ui = Simulator::with_size(settings(), size, harness.browser.view());
        let snapshot = ui.snapshot(&harness.browser.theme()).expect("可截圖");
        let theme = if dark { "dark" } else { "light" };
        let file = dir.join(format!("{name}-{theme}.png"));
        assert!(snapshot.matches_image(file).expect("可寫入"));
    }
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app split_snapshots -- --ignored --nocapture"]
fn split_snapshots() {
    let dir = std::env::temp_dir().join("voile-wpg4-snapshots");
    let _ = fs::remove_dir_all(&dir);
    let files = Files::new();
    let design = files.write("筆記/書庫設計.md", DESIGN);
    let diary = files.write("筆記/日誌.md", DIARY);
    let mut harness = with_libraries(&files, &[design.clone(), diary], &["筆記"]);
    harness.send(split(SplitMessage::Toggle));
    snap(&mut harness, &dir, "right-focused", NORMAL);
    harness.send(split(SplitMessage::Switch));
    harness.send(Message::Find(FindMessage::Open));
    harness.send(Message::Find(FindMessage::Changed("索引".to_owned())));
    snap(&mut harness, &dir, "find", NORMAL);
    snap(&mut harness, &dir, "find-small", SMALL);
    harness.send(Message::Find(FindMessage::Close));

    let block = harness.loaded().document.blocks()[2].id();
    harness.send(Message::Editor(editor::Message::Open {
        block,
        at: Point::ORIGIN,
        size: Size::new(100.0, 20.0),
    }));
    snap(&mut harness, &dir, "editing", NORMAL);
    harness.send(Message::Editor(editor::Message::Close));

    harness.send(Message::Organize(OrganizeMessage::Context {
        at: Point::new(400.0, 300.0),
        y: 150.0,
    }));
    snap(&mut harness, &dir, "context", NORMAL);
    harness.send(Message::Organize(OrganizeMessage::CloseContext));

    harness.type_at_start(2, "我的");
    files.write("筆記/書庫設計.md", &DESIGN.replace("全文索引", "全文搜尋"));
    harness.send(Message::Watch(Event::Changed(vec![design])));
    snap(&mut harness, &dir, "conflict", NORMAL);
    harness.choose(Choice::Compare);
    snap(&mut harness, &dir, "compare", NORMAL);
    snap(&mut harness, &dir, "compare-small", SMALL);

    let [left, _] = shown(&harness).unwrap();
    harness.send(split(SplitMessage::Collapse(left)));
    harness.send(Message::CloseTab(left));
    harness.send(split(SplitMessage::Toggle));
    snap(&mut harness, &dir, "blank", NORMAL);
    eprintln!("截圖：{}", dir.display());
}
