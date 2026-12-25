use std::io;
use std::path::PathBuf;

use super::{Language, Localized, PathFault, Reason};
use crate::batch::SkipReason;
use crate::create::{CreateError, NameError, document_name};
use crate::delete::{RecycleError, RecycleFault};
use crate::document::Document;
use crate::draft::DraftError;
use crate::graph::GraphError;
use crate::library::{Access, LibraryError};
use crate::organize::{OrganizeError, default_split_paths, file_name_for, split_sections};
use crate::tags::{FieldProblem, TagError, TagProblem};

fn assert_shown(error: &impl Localized, english: &str, japanese: &str) {
    assert_eq!(error.localized(Language::English), english);
    assert_eq!(error.localized(Language::Japanese), japanese);
    assert_eq!(
        error.localized(Language::TraditionalChinese),
        error.to_string()
    );
}

fn path(name: &str) -> PathBuf {
    PathBuf::from(name)
}

#[test]
fn access_labels_are_translated() {
    assert_shown(&Access::Hidden, "Hidden", "非表示");
    assert_shown(&Access::ReadOnly, "Read-only", "読み");
    assert_shown(&Access::Editable, "Editable", "編集可能");
}

#[test]
fn errors_inside_errors_change_language_too() {
    let source = io::Error::from(PathFault::NotAFolder);
    let not_folder = LibraryError::NotADirectory {
        path: path("a"),
        source,
    };
    assert_shown(
        &OrganizeError::from(GraphError::from(not_folder)),
        "a isn't a usable folder: It isn't a folder",
        "a は使用できるフォルダーではありません：フォルダーではありません",
    );
    assert_shown(
        &CreateError::from(NameError::Forbidden('?')),
        "This character can't be used in a name: ?",
        "名前に「?」は使えません",
    );
    assert_shown(
        &RecycleError::Failed(RecycleFault::Code(5)),
        "The system couldn't move it to the Recycle Bin: Another app may be using it, or you \
         may not have permission (code 0x00000005)",
        "システムがごみ箱に移動できませんでした：別のアプリが使用しているか、権限がない可能性が\
         あります（コード 0x00000005）",
    );
    assert_shown(
        &OrganizeError::Interrupted {
            path: path("b.md"),
            reason: Reason::new(SkipReason::Missing),
            written: vec![path("a.md")],
        },
        "Couldn't write to b.md: The file no longer exists (files already written: 1; no files \
         were deleted)",
        "b.md に書き込めませんでした：ファイルが存在しなくなりました（1 件のファイルは書き込み済み\
         で、削除したファイルはありません）",
    );
}

#[test]
fn front_matter_problems_read_as_one_sentence() {
    assert_shown(
        &TagError::Unsupported {
            reason: FieldProblem::NestedList,
        },
        "The front matter field tags can't be changed automatically because it is a nested \
         list, so edit the file directly",
        "フロントマターの tags は入れ子のリストになっているため、自動では変更できません（ファイルを\
         直接編集してください）",
    );
    assert_shown(
        &TagError::InvalidTag {
            tag: "a\nb".to_owned(),
            reason: TagProblem::Control,
        },
        "The tag \"a\nb\" contains line breaks or control characters",
        "タグ「a\nb」に改行か制御文字が含まれています",
    );
}

#[test]
fn parser_explanations_stay_but_fixed_chinese_ones_do_not() {
    let shown = |source: serde_json::Error| {
        let path = path("a.json");
        DraftError::Corrupt { path, source }.localized(Language::English)
    };
    let broken = serde_json::from_str::<bool>("{").unwrap_err();
    let expected = format!("The draft a.json is corrupted: {broken}");
    assert_eq!(shown(broken), expected);
    let custom = serde_json::from_str::<crate::draft::ContentHash>("\"x\"").unwrap_err();
    assert_eq!(shown(custom), "The draft a.json is corrupted: invalid data");
}

#[test]
fn untitled_documents_are_named_in_the_language_and_the_name_is_valid() {
    for (language, untitled) in [
        (Language::TraditionalChinese, "未命名"),
        (Language::English, "Untitled"),
        (Language::Japanese, "無題"),
    ] {
        assert_eq!(file_name_for("...", language), untitled);
        assert_eq!(document_name(untitled), Ok(format!("{untitled}.md")));
        let sections = split_sections(&Document::new("# ?\n\na\n\n# ?\n\nb\n"), 1);
        let paths = default_split_paths(&path("notes.md"), &sections, language);
        let names = ["", "-2"].map(|serial| path("notes").join(format!("{untitled}{serial}.md")));
        assert_eq!(paths, names);
    }
}
