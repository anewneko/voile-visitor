use super::harness::{Files, Harness};
use super::language_window::assert_window_translated;
use crate::browser::Message;
use crate::browser::imaging::ImageMessage;
use crate::browser::mode::Mode;
use crate::browser::split::SplitMessage;

#[test]
fn the_bar_about_web_images_changes_language() {
    let files = Files::new();
    let path = files.write("a.md", "![one](http://127.0.0.1:1/x.png)\n");
    let mut harness = Harness::new(&[]);
    harness.browser.images.cache = None;
    harness.send(Message::FilesChosen(vec![path]));
    let bar = [
        "這份文件有 1 張網路圖片沒有載入。載入時，圖片所在的伺服器會得知你的 IP 位址與開啟時間。",
        "載入網路圖片",
        "一律信任這個網域",
    ];
    assert_window_translated(&harness, &bar);
    harness.send(Message::Split(SplitMessage::Toggle));
    assert_window_translated(&harness, &bar);
    harness.send(Message::Images(ImageMessage::LoadAll));
    assert!(harness.browser.image_bar().is_none());
}

#[test]
fn an_empty_document_invites_typing_in_the_current_language() {
    let files = Files::new();
    let path = files.write("a.md", "");
    let mut harness = Harness::new(&[path]);
    assert_window_translated(&harness, &["空白文件，點這裡開始輸入"]);
    harness.send(Message::SetMode(Mode::Locked));
    assert_window_translated(&harness, &["空白文件。此分頁已鎖定編輯（Ctrl+E 解除）"]);
}
