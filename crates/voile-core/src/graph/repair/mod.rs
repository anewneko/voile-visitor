//! 斷鏈修復：把書庫裡連到同一個不見的目標的連結，一次改連到使用者選的新目標。
//!
//! [`repair_options`] 列出候選，[`plan_repair`] 算好每份文件改寫後的內容（不寫檔），確認後由
//! [`repair`] 寫入；另一種處理方式是用 [`create_missing`] 建立缺少的文件。只替換連結目標那一段，
//! 規則和移動、改名相同。

mod candidates;
mod creation;
mod relink;
mod similar;

use std::fs;
use std::path::PathBuf;

use thiserror::Error;

use super::query::Checker;
use super::relocate::read;
use super::{BrokenReason, BrokenTarget, GraphError, PlannedEdit, headings};
use crate::batch::Skipped;
use crate::create::CreateError;
use crate::document::Document;
use crate::draft::save;
use crate::language::{Reason, localized};
use crate::library::{
    FulltextReader, IndexedDocument, Library, LibraryEntry, LibraryError, Registry, SourceLink,
    join, relative_key,
};
use creation::library_of;
use relink::{Found, rewritten};

pub use candidates::{Candidates, DocumentCandidate, HeadingCandidate};
pub use creation::{Created, Creation, create_missing, plan_creation};

/// 無法修復斷鏈的原因。
#[derive(Debug, Error)]
pub enum RepairError {
    /// 連結關係或書庫的錯誤。
    #[error(transparent)]
    Graph(#[from] GraphError),
    /// 無法建立檔案或資料夾。
    #[error(transparent)]
    Create(#[from] CreateError),
    /// 目標在磁碟上已經找得到。
    #[error(
        "目標在磁碟上找得到，不需要修復：{}。文件有未存的變更時，請先儲存再試",
        path.display()
    )]
    NotBroken {
        /// 目標檔案。
        path: PathBuf,
    },
    /// 斷鏈的原因和打開修復時不同（例如檔案在這期間被刪除）。
    #[error("{} 在這期間被移動或刪除，請重新開啟修復", path.display())]
    Changed {
        /// 目標檔案。
        path: PathBuf,
    },
    /// 選的新目標已經不在了。
    #[error("選的檔案或標題已經不存在，請重新選擇")]
    Gone,
    /// 位置經過捷徑（符號連結、junction）。
    #[error("{} 經過捷徑，實際位置可能在書庫外", path.display())]
    Shortcut {
        /// 要建立的文件。
        path: PathBuf,
    },
    /// 要當成資料夾的位置是一個檔案。
    #[error("{} 是檔案，不能在裡面建立文件", path.display())]
    NotFolder {
        /// 那個檔案。
        path: PathBuf,
    },
}

localized! {
    RepairError {
        Graph(error) => { en: "{error}", ja: "{error}" },
        Create(error) => { en: "{error}", ja: "{error}" },
        NotBroken { path } => {
            en: "The target exists on disk and doesn't need to be repaired: {path}. If the \
                 document has unsaved changes, save it and try again.",
            ja: "リンク先はディスク上にあり、修復は不要です：{path}。ドキュメントに未保存の変更\
                 があるときは、保存してからもう一度試してください。",
        },
        Changed { path } => {
            en: "{path} was moved or deleted in the meantime. Open the repair dialog again.",
            ja: "この間に {path} が移動または削除されました。リンクの修復を開き直してください。",
        },
        Gone => {
            en: "The selected file or heading no longer exists. Select another one.",
            ja: "選択したファイルか見出しはもう存在しません。選び直してください。",
        },
        Shortcut { path } => {
            en: "{path} goes through a symbolic link, so its actual location may be outside the \
                 library",
            ja: "{path} はシンボリックリンクを経由していて、実際の場所がライブラリの外の可能性\
                 があります",
        },
        NotFolder { path } => {
            en: "{path} is a file, so a document can't be created inside it",
            ja: "{path} はファイルなので、中にドキュメントを作成できません",
        },
    }
}

impl From<LibraryError> for RepairError {
    fn from(error: LibraryError) -> Self {
        Self::Graph(error.into())
    }
}

/// 使用者選的新目標。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Replacement {
    /// 找不到檔案時：改連到同一個書庫裡的這份文件，各連結的錨點保留。
    Document(PathBuf),
    /// 找不到標題時：改連到同一份文件的這個錨點。
    Heading(String),
}

/// 一個不見的目標可以怎麼修復。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepairOptions {
    /// 目標所屬的書庫。
    pub library: LibraryEntry,
    /// 不見的目標。
    pub target: BrokenTarget,
    /// 連到它的連結數（依索引）。
    pub links: usize,
    /// 其中指定了標題的連結數。
    pub anchored: usize,
    /// 候選，最可能的排前面。
    pub candidates: Candidates,
    /// 因為太多而沒有列出的候選數。
    pub omitted: usize,
    /// 在連結指向的位置建立文件；不能建立時是原因。找不到標題時為 `None`（檔案已經存在）。
    pub creation: Option<Result<Creation, Reason>>,
}

/// 對一份文件的修復。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepairEdit {
    /// 文件相對於書庫根目錄的路徑，以 `/` 分隔。
    pub relative: String,
    /// 文件的標題；沒有時為 `None`。
    pub title: Option<String>,
    /// 改寫的內容。
    pub edit: PlannedEdit,
    /// 改寫後，還會有幾個連結的標題在新文件裡找不到。
    pub lost: usize,
}

/// 修復前算好的所有修改。可以先拿掉不想改的 [`RepairPlan::edits`]，再用 [`repair`] 執行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepairPlan {
    /// 目標所屬的書庫。
    pub library: LibraryEntry,
    /// 不見的目標。
    pub target: BrokenTarget,
    /// 新目標。
    pub replacement: Replacement,
    /// 要改寫的文件，依路徑排序。
    pub edits: Vec<RepairEdit>,
    /// 有連結連到目標、但寫法無法只改目標那一段的文件與連結數；這些連結不會修改。
    pub unwritable: Vec<(PathBuf, usize)>,
    /// 無法讀取或不是 UTF-8 的文件與原因；不會修改。
    pub unreadable: Vec<(PathBuf, Reason)>,
}

/// [`repair`] 的結果。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RepairReport {
    /// 已寫入的文件與改寫的連結數。
    pub updated: Vec<(PathBuf, usize)>,
    /// 沒有寫入的文件與原因（例如計畫之後被其他程式修改過）。
    pub skipped: Vec<Skipped>,
    /// 更新書庫索引失敗時的原因；文件已經處理完，之後的掃描會補上。
    pub index_problem: Option<Reason>,
}

/// 列出 `target` 的候選，以及能不能建立缺少的文件。不修改任何檔案，只會先更新索引（掃描書庫）。
pub fn repair_options(
    registry: &Registry,
    target: &BrokenTarget,
) -> Result<RepairOptions, RepairError> {
    let survey = Survey::new(registry, target)?;
    let links = survey.links()?;
    let (candidates, omitted) = match &target.heading {
        None => candidates::documents(&survey.documents, &survey.relative),
        Some(heading) => candidates::sections(&read(&target.path)?.0, heading),
    };
    let creation = target
        .heading
        .is_none()
        .then(|| plan_creation(registry, &target.path).map_err(Reason::new));
    Ok(RepairOptions {
        library: survey.entry.clone(),
        target: target.clone(),
        links: links.len(),
        anchored: links
            .iter()
            .filter(|link| link.link.anchor.is_some())
            .count(),
        candidates,
        omitted,
        creation,
    })
}

/// 規劃把書庫裡連到 `target` 的連結全部改連到 `replacement`。不修改任何檔案，只會先更新索引。
///
/// 連結以各文件目前在磁碟上的內容為準。
pub fn plan_repair(
    registry: &Registry,
    target: &BrokenTarget,
    replacement: &Replacement,
) -> Result<RepairPlan, RepairError> {
    let survey = Survey::new(registry, target)?;
    check_replacement(target, replacement)?;
    let names = match replacement {
        Replacement::Document(path) => {
            let relative = survey.entry.relative(path).unwrap_or_default();
            survey
                .reader
                .anchors_of(&relative)?
                .ok_or(RepairError::Gone)?
        }
        Replacement::Heading(anchor) => vec![anchor.clone()],
    };
    let mut plan = RepairPlan {
        library: survey.entry.clone(),
        target: target.clone(),
        replacement: replacement.clone(),
        edits: Vec::new(),
        unwritable: Vec::new(),
        unreadable: Vec::new(),
    };
    let mut sources = survey.links()?;
    sources.dedup_by(|a, b| a.source == b.source);
    let root = survey.entry.root();
    for SourceLink { source, title, .. } in sources {
        let path = join(root, &source);
        let (text, base) = match read(&path) {
            Ok(found) => found,
            Err(error) => {
                plan.unreadable.push((path, Reason::new(error)));
                continue;
            }
        };
        let found = Found::count(&text, &path, root, target, &names);
        if found.unwritable > 0 {
            plan.unwritable.push((path.clone(), found.unwritable));
        }
        let rewrite = rewritten(&text, &path, root, target, replacement);
        if rewrite.is_changed() {
            plan.edits.push(RepairEdit {
                relative: source,
                title,
                edit: PlannedEdit {
                    path,
                    base,
                    rewrite,
                },
                lost: found.lost,
            });
        }
    }
    Ok(plan)
}

/// 執行 [`plan_repair`] 的計畫：逐份寫入（寫暫存檔再改名），再更新索引。
///
/// 每份文件寫入前都重讀比對，計畫之後內容被改過的不寫入，記在 [`RepairReport::skipped`]。
/// 新目標已經不在時什麼都不改。
pub fn repair(registry: &Registry, plan: &RepairPlan) -> Result<RepairReport, RepairError> {
    check_replacement(&plan.target, &plan.replacement)?;
    let mut report = RepairReport::default();
    for RepairEdit { edit, .. } in &plan.edits {
        let path = edit.path.clone();
        match save(&edit.path, &edit.rewrite.text, edit.base) {
            Ok(_) => report.updated.push((path, edit.rewrite.count)),
            Err(error) => report.skipped.push(Skipped {
                path,
                reason: error.into(),
            }),
        }
    }
    let changed: Vec<PathBuf> = plan
        .edits
        .iter()
        .map(|edit| edit.edit.path.clone())
        .collect();
    let indexed = Library::open(&plan.library, &registry.index_file(&plan.library))
        .and_then(|mut library| library.apply(&changed));
    report.index_problem = indexed.err().map(Reason::new);
    Ok(report)
}

struct Survey<'a> {
    entry: &'a LibraryEntry,
    target: &'a BrokenTarget,
    relative: String,
    documents: Vec<IndexedDocument>,
    reader: FulltextReader,
}

impl<'a> Survey<'a> {
    fn new(registry: &'a Registry, target: &'a BrokenTarget) -> Result<Self, RepairError> {
        let entry = library_of(registry, &target.path)?;
        let relative = entry.relative(&target.path).unwrap_or_default();
        let mut library = Library::open(entry, &registry.index_file(entry))?;
        library.scan(|_| {})?;
        let documents = library.documents()?;
        drop(library);
        let reader = FulltextReader::open(&registry.index_file(entry), entry.root())?;
        let wanted = match target.heading {
            None => BrokenReason::Missing,
            Some(_) => BrokenReason::Anchor,
        };
        let reason = Checker::new(&reader).reason(&relative, target.heading.as_deref())?;
        if reason != Some(wanted) {
            let path = target.path.clone();
            return Err(match reason {
                Some(_) => RepairError::Changed { path },
                None => RepairError::NotBroken { path },
            });
        }
        Ok(Self {
            entry,
            target,
            relative,
            documents,
            reader,
        })
    }

    fn links(&self) -> Result<Vec<SourceLink>, RepairError> {
        let key = relative_key(&self.relative);
        let mut found = self.reader.all_links()?;
        found.retain(|link| {
            relative_key(&link.link.target) == key && self.target.takes(link.link.anchor.as_deref())
        });
        Ok(found)
    }
}

fn check_replacement(target: &BrokenTarget, replacement: &Replacement) -> Result<(), RepairError> {
    let there = match (replacement, &target.heading) {
        (Replacement::Document(path), None) => fs::metadata(path).is_ok_and(|meta| meta.is_file()),
        (Replacement::Heading(anchor), Some(_)) => headings(&Document::new(read(&target.path)?.0))
            .iter()
            .any(|heading| heading.name == *anchor),
        _ => false,
    };
    if there {
        Ok(())
    } else {
        Err(RepairError::Gone)
    }
}
