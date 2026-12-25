use std::fs;

use super::harness::{Files, Harness};
use super::links::{in_library, index_changed};
use super::repair::{REPAIR, form, open_from_list, options, repair, right_click_link, shows};
use super::source_menu::pick;
use crate::browser::dialog::Dialog;
use crate::browser::links::RepairMessage;

fn with_link(files: &Files, dest: &str) -> Harness {
    let path = files.write("books/a.md", &format!("[連結](<{dest}>)\n"));
    in_library(files, &[path])
}

#[test]
fn creating_the_missing_document_opens_it_and_clears_the_link() {
    let files = Files::new();
    let mut harness = with_link(&files, "新 資料夾/深/b.md#節");
    right_click_link(&mut harness, 0);
    pick(&mut harness, REPAIR);
    pick(&mut harness, "建立缺少的文件…");
    assert!(shows(&harness.browser, "這些資料夾還不存在，會一起建立："));
    assert!(shows(
        &harness.browser,
        "有 1 個連結指定了標題，空白文件還沒有那些標題，建立後會變成「找不到標題」。"
    ));
    let made = files.path("books/新 資料夾/深/b.md");
    assert!(!files.path("books/新 資料夾").exists());
    pick(&mut harness, "建立並開啟");
    assert_eq!(fs::read(&made).unwrap(), b"");
    assert!(harness.browser.dialog.is_none());
    assert_eq!(harness.active_path(), made);
    assert!(harness.loaded().editor.is_editing());
    assert!(
        harness.status().starts_with("已新增"),
        "{}",
        harness.status()
    );
    harness.send(crate::browser::Message::Back);
    assert_eq!(
        fs::read_to_string(files.path("books/a.md")).unwrap(),
        "[連結](<新 資料夾/深/b.md#節>)\n"
    );
    index_changed(&mut harness);
    open_from_list(&mut harness, 0);
    assert_eq!(options(&harness).target.heading.as_deref(), Some("節"));
}

#[test]
fn names_the_library_does_not_take_cannot_be_created() {
    let files = Files::new();
    let mut harness = with_link(&files, "圖/說明.pdf");
    open_from_list(&mut harness, 0);
    let creation = options(&harness).creation.as_ref().expect("找不到檔案");
    assert!(
        creation
            .as_ref()
            .unwrap_err()
            .to_string()
            .contains("不會被書庫收錄")
    );
    pick(&mut harness, "建立缺少的文件…");
    repair(&mut harness, RepairMessage::Create);
    assert!(!files.path("books/圖").exists());
    assert!(shows(
        &harness.browser,
        "書庫裡沒有檔名相同或相近的文件。要改連到別的檔案，請直接編輯連結。"
    ));
}

#[test]
fn a_file_that_appeared_in_the_meantime_is_not_overwritten() {
    let files = Files::new();
    let mut harness = with_link(&files, "b.md");
    open_from_list(&mut harness, 0);
    repair(&mut harness, RepairMessage::AskCreate);
    let path = files.write("books/b.md", "別人先建立的\n");
    repair(&mut harness, RepairMessage::Create);
    assert_eq!(fs::read_to_string(path).unwrap(), "別人先建立的\n");
    let problem = form(&harness).problem.clone().expect("有說明");
    assert!(problem.to_string().contains("已經存在"), "{problem}");
    assert!(!harness.browser.is_showing(&Dialog::Library));
}
