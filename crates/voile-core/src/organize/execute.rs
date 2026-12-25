use std::fs;
use std::path::{Path, PathBuf};

use thiserror::Error;

use super::{FileChange, OrganizeError, Reorganization, Role};
use crate::delete::{Recycle, RecycleError};
use crate::draft::{ContentHash, current_hash, save, save_anyway};
use crate::language::{Reason, localized};
use crate::library::{Library, Registry};

/// [`execute`] 的結果。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OrganizeReport {
    /// 建立或改寫的檔案與其中改寫的連結數（[`Reorganization::changes`] 中寫入的那些）。
    pub written: Vec<(PathBuf, usize)>,
    /// 已經不在原處的原檔：移到資源回收筒的，以及 [`OrganizeReport::destroyed`]。
    pub deleted: Vec<PathBuf>,
    /// 要移到資源回收筒、但仍留在原處的原檔與原因（例如放不進去、確認後又被修改過）。
    pub kept: Vec<(PathBuf, Reason)>,
    /// 系統沒有照要求放進資源回收筒、已經直接刪除的原檔（[`RecycleError::Destroyed`]）。
    pub destroyed: Vec<PathBuf>,
    /// 只改連結、已更新的其他文件與改寫的連結數。
    pub updated: Vec<(PathBuf, usize)>,
    /// 沒有更新的其他文件與原因（例如計畫之後被其他程式修改過）。
    pub skipped: Vec<(PathBuf, Reason)>,
    /// 更新書庫索引失敗時的原因；檔案本身已經處理完，之後的掃描會補上。
    pub index_problem: Option<Reason>,
}

/// 執行 [`super::plan_move_blocks`]、[`super::plan_split`]、[`super::plan_merge`] 的計畫。
///
/// 先重讀所有內容會變的檔案：任何一份和計畫時不同（新檔已經存在）就什麼都不寫，回傳
/// [`OrganizeError::Changed`]。接著依序寫入（新內容所在的地方 → 來源），每份都寫暫存檔再改名；
/// 中途失敗就停下、不刪除任何檔案，回傳 [`OrganizeError::Interrupted`]。
///
/// 全部寫完、重讀確認內容無誤後，才用 `bin`（正式使用是 [`crate::delete::recycle`]）把被併入的原檔
/// 移到資源回收筒，並在書庫索引記一筆移動紀錄（到合併後的文件）。放不進去的原檔留在原處，記在
/// [`OrganizeReport::kept`]，其他部分照常完成。最後改寫其他文件的連結（計畫後被改過的跳過）並更新索引。
pub fn execute(
    registry: &Registry,
    plan: &Reorganization,
    bin: Recycle,
) -> Result<OrganizeReport, OrganizeError> {
    for change in &plan.changes {
        if !is_at(&change.path, change.base) {
            return Err(OrganizeError::Changed {
                path: change.path.clone(),
            });
        }
    }
    let library = Library::open(&plan.library, &registry.index_file(&plan.library));
    let mut report = OrganizeReport::default();
    write_all(plan, &mut report)?;
    let problem = recycle_originals(plan, library.as_ref().ok(), bin, &mut report);
    for edit in &plan.others {
        match save(&edit.path, &edit.rewrite.text, edit.base) {
            Ok(_) => report.updated.push((edit.path.clone(), edit.rewrite.count)),
            Err(error) => report.skipped.push((edit.path.clone(), Reason::new(error))),
        }
    }
    let mut changed: Vec<PathBuf> = plan
        .changes
        .iter()
        .map(|change| change.path.clone())
        .collect();
    changed.extend(plan.others.iter().map(|edit| edit.path.clone()));
    let indexed = library.and_then(|mut library| library.apply(&changed));
    report.index_problem = problem.or(indexed.err().map(Reason::new));
    Ok(report)
}

#[derive(Debug, Error)]
enum Obstacle {
    #[error("{} 寫入後又被其他程式修改，所以沒有刪除", path.display())]
    Rewritten { path: PathBuf },
    #[error("合併途中被其他程式修改或移走，所以沒有刪除")]
    Changed,
    #[error("檔案已經存在")]
    Exists,
}

localized! {
    Obstacle {
        Rewritten { path } => {
            en: "{path} was modified by another app after the merge was written, so the original \
                 file wasn't deleted",
            ja: "結合した {path} が書き込みの後に別のアプリで変更されたため、元のファイルは削除\
                 していません",
        },
        Changed => {
            en: "It was modified or moved by another app during the merge, so it wasn't deleted",
            ja: "結合中に別のアプリで変更または移動されたため、削除していません",
        },
        Exists => { en: "The file already exists", ja: "ファイルはすでに存在します" },
    }
}

fn is_at(path: &Path, expected: Option<ContentHash>) -> bool {
    current_hash(path).ok().flatten() == expected
}

fn write_all(plan: &Reorganization, report: &mut OrganizeReport) -> Result<(), OrganizeError> {
    for change in &plan.changes {
        let Some(text) = &change.text else {
            continue;
        };
        if let Err(reason) = write(change, text) {
            return Err(OrganizeError::Interrupted {
                path: change.path.clone(),
                reason,
                written: report
                    .written
                    .iter()
                    .map(|(path, _)| path.clone())
                    .collect(),
            });
        }
        report.written.push((change.path.clone(), change.links));
    }
    Ok(())
}

fn recycle_originals(
    plan: &Reorganization,
    library: Option<&Library>,
    bin: Recycle,
    report: &mut OrganizeReport,
) -> Option<Reason> {
    let mut problem = None;
    for change in plan.changes.iter().filter(|change| change.text.is_none()) {
        let path = &change.path;
        if let Some(reason) = unsafe_to_recycle(plan, change) {
            report.kept.push((path.clone(), reason));
            continue;
        }
        let record = library
            .zip(change.base)
            .zip(replacement(plan, path))
            .map(|((library, base), to)| library.record_move(path, &to, base));
        match bin(path) {
            Ok(_) => report.deleted.push(path.clone()),
            Err(RecycleError::Destroyed) => {
                report.deleted.push(path.clone());
                report.destroyed.push(path.clone());
            }
            Err(error) => {
                if let (Some(library), Some(Ok(Some(id)))) = (library, &record) {
                    let _ = library.forget_move(*id);
                }
                report.kept.push((path.clone(), Reason::new(error)));
            }
        }
        problem = problem.or(record.and_then(Result::err).map(Reason::new));
    }
    problem
}

fn unsafe_to_recycle(plan: &Reorganization, original: &FileChange) -> Option<Reason> {
    let lost = plan.changes.iter().find(|change| {
        let written = change.text.as_ref().map(ContentHash::of);
        written.is_some() && !is_at(&change.path, written)
    });
    if let Some(lost) = lost {
        return Some(Reason::new(Obstacle::Rewritten {
            path: lost.path.clone(),
        }));
    }
    (!is_at(&original.path, original.base)).then(|| Reason::new(Obstacle::Changed))
}

fn write(change: &FileChange, text: &str) -> Result<(), Reason> {
    let result = if let Some(base) = change.base {
        save(&change.path, text, base).map(drop)
    } else {
        if let Some(parent) = change.path.parent() {
            fs::create_dir_all(parent).map_err(Reason::new)?;
        }
        if fs::symlink_metadata(&change.path).is_ok() {
            return Err(Reason::new(Obstacle::Exists));
        }
        save_anyway(&change.path, text).map(drop)
    };
    result.map_err(Reason::new)
}

fn replacement(plan: &Reorganization, path: &Path) -> Option<PathBuf> {
    plan.map
        .replaced()
        .find(|(from, _)| crate::graph::same_path(from, path))
        .map(|(_, destination)| destination.path.clone())
        .filter(|_| {
            plan.changes
                .iter()
                .any(|change| change.role == Role::Deleted && change.path == path)
        })
}
