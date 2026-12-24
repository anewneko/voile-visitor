use std::fs;

use super::harness::{Files, Harness};
use super::language_window::{assert_status_translated, assert_window_translated};
use super::search::with_libraries;
use crate::browser::Message;
use crate::browser::batch::{Action, BatchMessage};
use crate::browser::search::SearchMessage;
use crate::browser::tagging::TagMessage;

fn send(harness: &mut Harness, message: BatchMessage) {
    harness.send(Message::Search(SearchMessage::Batch(message)));
}

fn all_selected(files: &Files) -> Harness {
    let text = "---\ntags: [cat]\n---\n# One\n\ncat cat\n\ncat\n\ncat\n\ncat\n\ncat\n";
    files.write("books/a.md", text);
    files.write("books/b.md", "---\ntags: [cat]\n---\n# Two\n\ndog\n");
    let open = files.write("books/c.md", "---\ntags: [cat]\n---\n# Three\n\ncat\n");
    let mut harness = with_libraries(files, &[open], &["books"]);
    harness.type_at_start(1, "mine");
    harness.send(Message::Escape);
    harness.send(Message::Tagging(TagMessage::Filter("cat".to_owned())));
    send(&mut harness, BatchMessage::SelectAll);
    harness
}

#[test]
fn tagging_and_archiving_many_documents_change_language() {
    let files = Files::new();
    let mut harness = all_selected(&files);
    assert_window_translated(
        &harness,
        &[
            "全選目前結果",
            "清除選取",
            "已選 3 份",
            "對已選的文件",
            "合併…",
        ],
    );
    let cases = [
        (
            Action::AddTags,
            "new",
            "對 3 份文件新增標籤「new」？",
            "新增標籤：",
        ),
        (
            Action::RemoveTags,
            "new",
            "從 3 份文件移除標籤「new」？",
            "移除標籤：",
        ),
        (Action::Archive, "", "將 3 份文件歸檔？", "歸檔："),
        (Action::Unarchive, "", "將 3 份文件取消歸檔？", "取消歸檔："),
    ];
    for (action, tag, question, done) in cases {
        send(&mut harness, BatchMessage::Open(action));
        if !tag.is_empty() {
            let note = "多個標籤以空白、逗號或頓號分開；含空白的標籤用引號包住。";
            assert_window_translated(&harness, &[note]);
            send(&mut harness, BatchMessage::Input(tag.to_owned()));
            send(&mut harness, BatchMessage::Submit);
        }
        assert_window_translated(
            &harness,
            &[
                question,
                "這個操作會直接寫入檔案，無法用 Ctrl+Z 復原。",
                "其中 1 份有未存的變更或草稿，會跳過（請先儲存或捨棄）。",
                "確定",
            ],
        );
        send(&mut harness, BatchMessage::Confirm);
        assert_status_translated(&harness, done);
        assert!(harness.status().ends_with("跳過 1 份"));
        assert_window_translated(&harness, &["關閉"]);
    }
}

#[test]
fn replacing_text_in_many_documents_changes_language() {
    let files = Files::new();
    let mut harness = all_selected(&files);
    send(&mut harness, BatchMessage::Open(Action::Replace));
    send(&mut harness, BatchMessage::Find("cat".to_owned()));
    send(&mut harness, BatchMessage::Submit);
    assert_window_translated(
        &harness,
        &[
            "預覽",
            "完全相符、區分大小寫（不是正規表示式）；frontmatter 內的文字不會被取代。",
            "One（a.md）　命中 6 處",
            "另有 1 份沒有命中。",
            "取代 1 份文件中的 6 處…",
        ],
    );
    send(&mut harness, BatchMessage::Apply);
    assert_window_translated(&harness, &["在 1 份文件中把「cat」取代為「」（共 6 處）？"]);
    fs::write(files.path("books/a.md"), "# One\n\ncat\n").unwrap();
    send(&mut harness, BatchMessage::Confirm);
    assert_status_translated(&harness, "取代文字：成功 0 份、跳過 1 份");
    send(&mut harness, BatchMessage::Open(Action::Replace));
    send(&mut harness, BatchMessage::Find("none".to_owned()));
    send(&mut harness, BatchMessage::Submit);
    assert_window_translated(&harness, &["已選的文件中沒有找到這段文字。"]);
}
