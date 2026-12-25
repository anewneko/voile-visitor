use std::io;
use std::path::Path;
use std::sync::Arc;

use voile_core::batch::{BatchReport, SkipReason};
use voile_core::delete::{RecycleError, RecycleFault};
use voile_core::diff::DiffError;
use voile_core::draft::{DraftError, SaveError};
use voile_core::graph::GraphError;
use voile_core::language::{Language, LanguageChoice, Reason};
use voile_core::library::LibraryError;
use voile_core::organize::OrganizeError;
use voile_core::tags::{FieldProblem, TagError};

use crate::i18n::conflict::Notice;
use crate::i18n::organize_plan::{Confirm, Outcome, Warning};
use crate::i18n::saving::{Draft, Save};
use crate::i18n::{Phrase, apply};

fn denied() -> io::Error {
    io::Error::other("denied")
}

pub(super) fn unusable(path: &Path) -> Phrase {
    LibraryError::Unavailable {
        root: path.to_path_buf(),
        source: denied(),
    }
    .into()
}

pub(super) fn existing(path: &Path) -> Phrase {
    let path = path.to_path_buf();
    OrganizeError::from(GraphError::Exists { path }).into()
}

pub(super) fn not_text(path: &Path) -> Reason {
    let path = path.to_path_buf();
    Reason::new(GraphError::NotUtf8 { path })
}

pub(super) fn incomparable(path: &Path) -> Phrase {
    let path = path.to_path_buf();
    DiffError::InvalidUtf8 { path }.into()
}

pub(super) fn nested_tags() -> TagError {
    TagError::Unsupported {
        reason: FieldProblem::NestedList,
    }
}

pub(super) fn unwritable(path: &Path) -> Phrase {
    let path = path.to_path_buf();
    let source = denied();
    SaveError::Write { path, source }.into()
}

pub(super) fn lost_draft(path: &Path) -> Phrase {
    let path = path.to_path_buf();
    let source = denied();
    DraftError::Io { path, source }.into()
}

pub(super) fn skipped(paths: [&Path; 4]) -> Arc<Result<BatchReport, Phrase>> {
    let reasons = [
        SkipReason::Unsaved,
        SkipReason::Changed,
        SkipReason::Missing,
        nested_tags().into(),
    ];
    let mut report = BatchReport::default();
    for (path, reason) in paths.into_iter().zip(reasons) {
        report.skip(path.to_path_buf(), reason);
    }
    Arc::new(Ok(report))
}

fn shown(phrase: impl Fn() -> Phrase) -> [String; 2] {
    [Language::English, Language::Japanese].map(|language| {
        apply(LanguageChoice::Fixed(language));
        phrase().to_string()
    })
}

#[test]
fn draft_problems_read_as_one_sentence() {
    let path = Path::new("a.json");
    assert_eq!(
        shown(|| Draft::NotClosed {
            error: lost_draft(path)
        }
        .into()),
        [
            "The tab wasn't closed because the draft couldn't be kept: Couldn't access the draft \
             a.json: denied",
            "下書きを残せないため、タブを閉じていません：下書き a.json にアクセスできませんでした：\
             denied",
        ]
    );
    assert_eq!(
        shown(|| Save::DraftLeft {
            error: lost_draft(path)
        }
        .into()),
        [
            "Saved, but there was a problem with the draft: Couldn't access the draft a.json: \
             denied",
            "保存しましたが、下書きに問題があります：下書き a.json にアクセスできませんでした：\
             denied",
        ]
    );
}

#[test]
fn comparing_and_organizing_problems_read_as_one_sentence() {
    let path = Path::new("a.md");
    let name = || "a.md".to_owned();
    assert_eq!(
        shown(|| Notice::CannotCompare {
            error: incomparable(path)
        }
        .into()),
        [
            "Couldn't compare: The content of a.md isn't UTF-8 text",
            "比較できませんでした：a.md の内容は UTF-8 のテキストではありません",
        ]
    );
    assert_eq!(
        shown(|| Confirm::Unreadable {
            path: name(),
            reason: not_text(path).into()
        }
        .into()),
        [
            "• Couldn't be read and won't be updated: a.md (a.md isn't UTF-8 text)",
            "・読み取れないため更新されません：a.md（a.md は UTF-8 のテキストではありません）",
        ]
    );
    assert_eq!(
        shown(|| Warning::TagsNotMerged {
            reason: nested_tags().into()
        }
        .into()),
        [
            "• The tags can't be merged into the first document: The front matter field tags \
             can't be changed automatically because it is a nested list, so edit the file directly",
            "・タグを最初のドキュメントにまとめられません：フロントマターの tags は入れ子のリストに\
             なっているため、自動では変更できません（ファイルを直接編集してください）",
        ]
    );
}

#[test]
fn recycling_problems_read_as_one_sentence() {
    let kept = |error: RecycleError| {
        shown(move || {
            Outcome::KeptBecause {
                path: "a.md".to_owned(),
                reason: error.clone().into(),
            }
            .into()
        })
    };
    assert_eq!(
        kept(RecycleError::TooBig),
        [
            "The original file is still at a.md: It's too big for the Recycle Bin, so it wasn't \
             deleted",
            "元のファイルは a.md に残っています：ごみ箱の容量を超えていて入らないため、削除していま\
             せん",
        ]
    );
    assert_eq!(
        kept(RecycleError::Failed(RecycleFault::Unexplained)),
        [
            "The original file is still at a.md: The system couldn't move it to the Recycle Bin: \
             Another app may be using it, or you may not have permission",
            "元のファイルは a.md に残っています：システムがごみ箱に移動できませんでした：別のアプリが\
             使用しているか、権限がない可能性があります",
        ]
    );
}
