use std::fs;
use std::path::{Path, PathBuf};

use super::GraphError;
use super::dest::same_path;
use super::rewrite::{Rewrite, rebase, retarget};
use crate::draft::{ContentHash, save};
use crate::library::{
    FulltextReader, Library, LibraryEntry, Registry, is_ignored, is_indexed_name,
};
use crate::link::normalize;

/// 移動或改名一份文件前算好的所有修改。用 [`execute`] 執行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovePlan {
    /// 文件所屬的書庫。
    pub library: LibraryEntry,
    /// 原本的位置（絕對路徑）。
    pub from: PathBuf,
    /// 新位置（絕對路徑）。
    pub to: PathBuf,
    /// 被移動的文件本身：對外的相對連結改寫後的內容（沒有要改的連結時 `count` 為 0）。
    pub moved: PlannedEdit,
    /// 連到它、需要改寫的其他文件，依路徑排序。
    pub others: Vec<PlannedEdit>,
    /// 索引說連到它、但無法讀取或不是 UTF-8 的文件與原因；這些文件不會被修改。
    pub unreadable: Vec<(PathBuf, String)>,
}

/// 對一份文件的修改。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedEdit {
    /// 檔案目前的位置。
    pub path: PathBuf,
    /// 計畫時檔案內容的雜湊值；執行時內容已改變就不寫入。
    pub base: ContentHash,
    /// 改寫的結果。
    pub rewrite: Rewrite,
}

/// [`execute`] 的結果。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MoveReport {
    /// 已更新的文件（被移動的文件用新位置）與改寫的連結數。
    pub updated: Vec<(PathBuf, usize)>,
    /// 沒有更新的文件與原因（例如計畫之後被其他程式修改過）。
    pub skipped: Vec<(PathBuf, String)>,
    /// 更新書庫索引失敗時的原因；檔案本身已經處理完，之後的掃描會補上。
    pub index_problem: Option<String>,
}

/// 規劃把書庫內的文件 `from` 移動或改名成 `to`：檢查新位置，找出連到它的文件並算好改寫後的內容。
/// 不修改任何檔案，只會先更新索引（掃描書庫），讓連結資料是最新的。
///
/// `to` 必須在同一個書庫內、會被書庫收錄（`.md`、`.markdown`）、而且還不存在（只改大小寫除外）。
pub fn plan_move(registry: &Registry, from: &Path, to: &Path) -> Result<MovePlan, GraphError> {
    let from = absolute(from)?;
    let to = absolute(to)?;
    let entry = registry
        .library_of(&from)
        .ok_or_else(|| GraphError::NotInLibrary { path: from.clone() })?
        .clone();
    check_destination(&entry, &from, &to)?;
    let (source, base) = read(&from)?;
    let root = Some(entry.root());
    let moved = PlannedEdit {
        path: from.clone(),
        base,
        rewrite: rebase(&source, &from, &to, root),
    };
    let mut library = Library::open(&entry, &registry.index_file(&entry))?;
    library.scan(|_| {})?;
    drop(library);
    let reader = FulltextReader::open(&registry.index_file(&entry), entry.root())?;
    let relative = entry.relative(&from).unwrap_or_default();
    let mut others = Vec::new();
    let mut unreadable = Vec::new();
    for referrer in reader.referrers(&relative)? {
        let path = referrer.document.path;
        match read(&path) {
            Ok((source, base)) => {
                let rewrite = retarget(&source, &path, root, &from, &to);
                if rewrite.is_changed() {
                    others.push(PlannedEdit {
                        path,
                        base,
                        rewrite,
                    });
                }
            }
            Err(error) => unreadable.push((path, error.to_string())),
        }
    }
    Ok(MovePlan {
        library: entry,
        from,
        to,
        moved,
        others,
        unreadable,
    })
}

/// 執行 [`plan_move`] 的計畫：移動檔案、寫入改寫後的內容、更新索引。
///
/// 搬檔前先在書庫索引記一筆移動紀錄（[`crate::library::MoveRecord`]），讓已經開著這份文件的
/// 程式找得到新位置；記不進去時照樣移動，原因放在 [`MoveReport::index_problem`]。
/// 先移動檔案，失敗時什麼都不改（也撤回移動紀錄）。之後每份文件各自寫入（寫暫存檔再改名）；
/// 計畫之後內容被改過的文件不寫入，記在 [`MoveReport::skipped`]。
pub fn execute(registry: &Registry, plan: &MovePlan) -> Result<MoveReport, GraphError> {
    check_destination(&plan.library, &plan.from, &plan.to)?;
    let moving = |source| GraphError::Move {
        from: plan.from.clone(),
        to: plan.to.clone(),
        source,
    };
    let library = Library::open(&plan.library, &registry.index_file(&plan.library));
    let record = match &library {
        Ok(library) => library.record_move(&plan.from, &plan.to, plan.moved.base),
        Err(_) => Ok(None),
    };
    let forget = || {
        if let (Ok(library), Ok(Some(id))) = (&library, &record) {
            let _ = library.forget_move(*id);
        }
    };
    if let Some(parent) = plan.to.parent()
        && let Err(error) = fs::create_dir_all(parent)
    {
        forget();
        return Err(moving(error));
    }
    if let Err(error) = fs::rename(&plan.from, &plan.to) {
        forget();
        return Err(moving(error));
    }
    let moved = PlannedEdit {
        path: plan.to.clone(),
        ..plan.moved.clone()
    };
    let mut report = write_edits(std::iter::once(&moved).chain(&plan.others));
    let mut changed = vec![plan.from.clone(), plan.to.clone()];
    changed.extend(plan.others.iter().map(|edit| edit.path.clone()));
    let indexed = library.and_then(|mut library| library.apply(&changed));
    report.index_problem = record
        .err()
        .or(indexed.err())
        .map(|error| error.to_string());
    Ok(report)
}

/// 移動或改名書庫內的文件，並更新所有連到它的連結（[`plan_move`] 加 [`execute`]）。
pub fn move_document(
    registry: &Registry,
    from: &Path,
    to: &Path,
) -> Result<(MovePlan, MoveReport), GraphError> {
    let plan = plan_move(registry, from, to)?;
    let report = execute(registry, &plan)?;
    Ok((plan, report))
}

pub(super) fn write_edits<'a>(edits: impl Iterator<Item = &'a PlannedEdit>) -> MoveReport {
    let mut report = MoveReport::default();
    for edit in edits.filter(|edit| edit.rewrite.is_changed()) {
        match save(&edit.path, &edit.rewrite.text, edit.base) {
            Ok(_) => report.updated.push((edit.path.clone(), edit.rewrite.count)),
            Err(error) => report.skipped.push((edit.path.clone(), error.to_string())),
        }
    }
    report
}

pub(super) fn absolute(path: &Path) -> Result<PathBuf, GraphError> {
    std::path::absolute(path)
        .map(|path| normalize(&path))
        .map_err(|source| GraphError::Read {
            path: path.to_path_buf(),
            source,
        })
}

fn check_destination(entry: &LibraryEntry, from: &Path, to: &Path) -> Result<(), GraphError> {
    let name = to.file_name().map(|name| name.to_string_lossy());
    if from != to && entry.contains(to) && !name.is_some_and(|name| is_indexed_name(&name)) {
        return Err(GraphError::Unindexed {
            path: to.to_path_buf(),
        });
    }
    check_place(entry, from, to)
}

pub(super) fn check_place(entry: &LibraryEntry, from: &Path, to: &Path) -> Result<(), GraphError> {
    if from == to {
        return Err(GraphError::SamePath);
    }
    let relative = entry
        .relative(to)
        .filter(|relative| !relative.is_empty())
        .ok_or_else(|| GraphError::OutsideLibrary {
            path: to.to_path_buf(),
        })?;
    if is_ignored(&relative) {
        return Err(GraphError::Unindexed {
            path: to.to_path_buf(),
        });
    }
    let only_case = same_path(from, to);
    if !only_case && fs::symlink_metadata(to).is_ok() {
        return Err(GraphError::Exists {
            path: to.to_path_buf(),
        });
    }
    Ok(())
}

pub(super) fn read(path: &Path) -> Result<(String, ContentHash), GraphError> {
    let bytes = fs::read(path).map_err(|source| GraphError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    let base = ContentHash::of(&bytes);
    let text = String::from_utf8(bytes).map_err(|_| GraphError::NotUtf8 {
        path: path.to_path_buf(),
    })?;
    Ok((text, base))
}
