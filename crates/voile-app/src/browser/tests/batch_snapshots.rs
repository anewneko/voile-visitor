use std::fs;

use super::harness::{Files, Harness};
use super::search::with_libraries;
use super::search_snapshots::snap;
use crate::browser::Message;
use crate::browser::batch::{Action, BatchMessage};
use crate::browser::search::SearchMessage;
use crate::browser::tagging::TagMessage;

fn send(harness: &mut Harness, message: BatchMessage) {
    harness.send(Message::Search(SearchMessage::Batch(message)));
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app batch_snapshots -- --ignored --nocapture"]
fn batch_snapshots() {
    let dir = std::env::temp_dir().join("voile-wpg1-snapshots");
    let _ = fs::remove_dir_all(&dir);
    let files = Files::new();
    files.write(
        "books/a.md",
        "---\ntags: [貓, 讀書]\n---\n# 貓的一天\n\n貓在窗邊睡了一整個下午，醒來又去找貓草。\n",
    );
    files.write(
        "books/b.md",
        "---\ntags: [貓, 狗]\n---\n# 貓與狗\n\n貓與狗是好朋友。\n",
    );
    files.write(
        "books/c.md",
        "---\ntags: [貓]\n---\n# 筆記\n\n沒有提到那個字。\n",
    );
    let a = files.path("books/a.md");
    let mut harness = with_libraries(&files, std::slice::from_ref(&a), &["books"]);
    harness.type_at_start(2, "我的");
    harness.send(Message::Tagging(TagMessage::Filter("貓".to_owned())));
    send(&mut harness, BatchMessage::Check(0, true));
    snap(&mut harness, &dir, "selected");
    send(&mut harness, BatchMessage::SelectAll);
    send(&mut harness, BatchMessage::Open(Action::RemoveTags));
    send(&mut harness, BatchMessage::ToggleTag("貓".to_owned()));
    snap(&mut harness, &dir, "remove");
    send(&mut harness, BatchMessage::Submit);
    snap(&mut harness, &dir, "confirm");
    send(&mut harness, BatchMessage::Open(Action::Replace));
    send(&mut harness, BatchMessage::Find("貓".to_owned()));
    send(&mut harness, BatchMessage::With("虎".to_owned()));
    send(&mut harness, BatchMessage::Submit);
    snap(&mut harness, &dir, "preview");
    send(&mut harness, BatchMessage::Open(Action::Archive));
    send(&mut harness, BatchMessage::Confirm);
    snap(&mut harness, &dir, "outcome");
    eprintln!("截圖：{}", dir.display());
}
