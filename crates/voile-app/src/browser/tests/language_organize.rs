use std::sync::Arc;

use voile_core::delete::RecycleError;
use voile_core::language::{Language, LanguageChoice, Reason};
use voile_core::organize::Warning;

use super::harness::{Files, Harness};
use super::language_window::{assert_status_translated, assert_window_translated};
use super::links::in_library;
use super::marking::select_blocks;
use crate::browser::Message;
use crate::browser::dialog::Dialog;
use crate::browser::organize::{Edit, OrganizeMessage, Start, Step};
use crate::i18n::apply;

const SOURCE: &str =
    "# One\n\nfirst [x][y]\n\n## Two\n\nsecond\n\n## Three\n\nthird\n\n[y]: b.md\n";

fn send(harness: &mut Harness, message: OrganizeMessage) {
    harness.send(Message::Organize(message));
}

fn start(harness: &mut Harness, start: Start) {
    send(harness, OrganizeMessage::Start(start));
}

fn edit(harness: &mut Harness, edit: Edit) {
    send(harness, OrganizeMessage::Edit(edit));
}

fn shelf(files: &Files) -> Harness {
    let path = files.write("books/a.md", SOURCE);
    files.write(
        "books/b.md",
        "---\ntags: [cat]\nkind: note\n---\n# Other\n\n[a](a.md#two)\n",
    );
    in_library(files, &[path])
}

#[test]
fn refusals_to_organize_change_language() {
    let files = Files::new();
    let mut harness = Harness::new(&[]);
    start(&mut harness, Start::Split);
    assert_status_translated(&harness, "沒有開啟的文件可以整理");
    let path = files.write("a.md", "plain\n");
    let mut harness = Harness::new(&[path]);
    start(&mut harness, Start::Split);
    assert_status_translated(&harness, "只有書庫內的文件可以搬移段落");
    let path = files.write("books/plain.md", "plain\n");
    let mut harness = in_library(&files, std::slice::from_ref(&path));
    start(&mut harness, Start::Split);
    assert_status_translated(&harness, "這份文件沒有標題，無法拆分");
    let whole = Start::Move {
        block: None,
        section: false,
    };
    start(&mut harness, whole);
    assert_status_translated(&harness, "請先選取要搬移的段落");
    start(&mut harness, Start::MergeFrom(vec![path]));
    assert_status_translated(&harness, "請至少選 2 份文件再合併");
}

#[test]
fn moving_blocks_changes_language_at_every_step() {
    let files = Files::new();
    let mut harness = shelf(&files);
    select_blocks(&mut harness, (0, 0), (1, 5));
    let blocks = Start::Move {
        block: None,
        section: false,
    };
    start(&mut harness, blocks.clone());
    assert_window_translated(
        &harness,
        &[
            "搬移段落",
            "要搬的範圍",
            "選取的 2 個區塊",
            "搬到哪裡",
            "書庫內的文件",
            "新文件…",
            "下一步",
        ],
    );
    edit(&mut harness, Edit::NewFile(true));
    assert_window_translated(&harness, &["新文件的路徑（相對於書庫根目錄）"]);
    edit(&mut harness, Edit::NewFile(false));
    edit(&mut harness, Edit::Filter("zzz".to_owned()));
    assert_window_translated(&harness, &["沒有符合的文件"]);
    edit(&mut harness, Edit::Target(files.path("books/b.md")));
    assert_window_translated(
        &harness,
        &[
            "文件開頭",
            "文件結尾",
            "「Other」之後",
            "「Other」這一節的最後",
        ],
    );
    send(&mut harness, OrganizeMessage::Plan);
    assert_window_translated(
        &harness,
        &["會改動這些檔案", "・b.md：移入 2 個區塊", "搬移", "返回"],
    );
    send(&mut harness, OrganizeMessage::Run);
    assert_status_translated(&harness, "已搬移 2 個段落，更新了 ");
}

#[test]
fn blocks_without_a_heading_go_to_an_untitled_document_in_the_language() {
    for (language, name) in [
        (Language::TraditionalChinese, "未命名.md"),
        (Language::English, "Untitled.md"),
        (Language::Japanese, "無題.md"),
    ] {
        let files = Files::new();
        let mut harness = shelf(&files);
        apply(LanguageChoice::Fixed(language));
        let paragraph = Start::Move {
            block: Some(3),
            section: false,
        };
        start(&mut harness, paragraph);
        edit(&mut harness, Edit::NewFile(true));
        send(&mut harness, OrganizeMessage::Plan);
        send(&mut harness, OrganizeMessage::Run);
        let created = files.path("books").join(name);
        assert!(created.is_file(), "{}", created.display());
    }
}

#[test]
fn splitting_changes_language_at_every_step() {
    let files = Files::new();
    let mut harness = shelf(&files);
    start(&mut harness, Start::Split);
    assert_window_translated(
        &harness,
        &[
            "拆分文件",
            "依哪一層標題拆分",
            "依 2 級標題（2 節）",
            "新文件",
            "原檔保留前言，被拆走的各節換成連到新文件的清單。",
        ],
    );
    edit(&mut harness, Edit::Level(2));
    files.write("books/a/taken.md", "# Taken\n");
    edit(&mut harness, Edit::Name(0, "taken".to_owned()));
    send(&mut harness, OrganizeMessage::Plan);
    assert_window_translated(&harness, &["無法進行", "返回", "取消"]);
    send(&mut harness, OrganizeMessage::Back);
    edit(&mut harness, Edit::Name(0, "two".to_owned()));
    send(&mut harness, OrganizeMessage::Plan);
    assert_window_translated(
        &harness,
        &[
            "・a.md：2 節換成連到新文件的清單",
            "・a/two.md：建立",
            "拆分",
        ],
    );
    send(&mut harness, OrganizeMessage::Run);
    assert_status_translated(&harness, "已拆成 2 份新文件，更新了 ");
}

#[test]
fn merging_changes_language_at_every_step() {
    let files = Files::new();
    let mut harness = shelf(&files);
    harness.browser.recycle = |_| Err(RecycleError::Unsupported);
    start(&mut harness, Start::Merge);
    edit(&mut harness, Edit::Add(files.path("books/b.md")));
    assert_window_translated(
        &harness,
        &[
            "合併文件",
            "合併的順序",
            "1. One　a.md（合併到這份）",
            "2. Other　b.md",
            "加入其他文件（點一下加到最後）",
        ],
    );
    send(&mut harness, OrganizeMessage::Plan);
    let path = files.path("books/b.md");
    let extra = [
        Warning::TagsNotMerged {
            reason: Reason::new(RecycleError::Disabled),
        },
        Warning::LowestLevel { path: path.clone() },
        Warning::UnknownAnchors {
            path: path.clone(),
            dests: vec!["#x".to_owned(), "#y".to_owned()],
        },
        Warning::Dangling {
            path,
            labels: vec!["y".to_owned()],
        },
    ];
    add_warnings(&mut harness, extra);
    assert_window_translated(
        &harness,
        &[
            "請注意",
            "・b.md 的 frontmatter 欄位 kind 會被捨棄（標籤會併入第一份）",
            "・b.md 有六級標題，下移後仍是六級",
            "・b.md 的連結 #x、#y 找不到對應的標題，只更新路徑",
            "・被搬走的段落用到 [y] 的定義，但定義留在 b.md（不會自動處理）",
            "・b.md：移到資源回收筒",
            "合併",
        ],
    );
    send(&mut harness, OrganizeMessage::Run);
    assert_window_translated(&harness, &["已完成，但有些項目沒有處理完："]);
    assert_status_translated(&harness, "已把 2 份文件合成一份，更新了 ");
    assert!(harness.status().ends_with("；1 份原檔還在原處"));
}

fn add_warnings(harness: &mut Harness, extra: impl IntoIterator<Item = Warning>) {
    let Some(Dialog::Organize(organize)) = &mut harness.browser.dialog else {
        panic!("彈窗應開著");
    };
    let Step::Confirm(plan) = &mut organize.step else {
        panic!("要確認");
    };
    Arc::make_mut(plan).warnings.extend(extra);
}
