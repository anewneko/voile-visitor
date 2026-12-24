use std::path::{Path, PathBuf};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use voile_core::graph;
use voile_core::tags;

use crate::books::Book;
use crate::guarding;
use crate::libraries::Purpose;
use crate::options::Options;
use crate::reading::{self, OpenBook, ReadParams};
use crate::retagging;

#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
pub(crate) struct MoveParams {
    #[schemars(
        description = "要移動的文件：絕對路徑（seek、catalog 回傳的 path），或相對於書庫根目錄的路徑（relative）"
    )]
    pub(crate) path: String,
    #[schemars(
        description = "path 是相對路徑時，所在書庫的名稱或根目錄；只有一個書庫有這個路徑時可省略"
    )]
    #[serde(default)]
    pub(crate) library: Option<String>,
    #[schemars(
        description = "新位置：絕對路徑，或相對於同一個書庫根目錄的路徑，例如 \"整理/新檔名.md\"。\
必須在同一個書庫內、副檔名是 .md 或 .markdown、而且還沒有檔案"
    )]
    pub(crate) to: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Moved {
    #[schemars(description = "移動後的文件資訊（path 是新位置）")]
    pub(crate) book: Book,
    #[schemars(description = "原本的位置（絕對路徑）")]
    pub(crate) from: PathBuf,
    #[schemars(description = "已改寫連結的文件（被移動的文件本身用新位置）與改寫的連結數")]
    pub(crate) updated: Vec<Updated>,
    #[schemars(
        description = "應該改寫但沒有改寫的文件與原因，例如在讀取之後被其他程式修改；這些文件的連結要自己處理"
    )]
    pub(crate) skipped: Vec<Skipped>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Updated {
    #[schemars(description = "文件的絕對路徑")]
    pub(crate) path: PathBuf,
    #[schemars(description = "改寫的連結數")]
    pub(crate) links: usize,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Skipped {
    #[schemars(description = "文件的絕對路徑")]
    pub(crate) path: PathBuf,
    #[schemars(description = "沒有改寫的原因")]
    pub(crate) reason: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Archived {
    #[schemars(description = "改寫後的文件資訊（archived 只在 true 時輸出）")]
    pub(crate) book: Book,
    #[schemars(description = "是否改寫了檔案；本來就是要的狀態時為 false")]
    pub(crate) written: bool,
}

pub(crate) fn move_book(options: &Options, params: &MoveParams) -> Result<Moved, String> {
    let mut open = reading::open_book(
        options,
        Purpose::Write,
        &params.path,
        params.library.as_deref(),
    )?;
    let to = destination(&open, &params.to)?;
    let (plan, report) =
        graph::move_document(&open.registry, &open.path, &to).map_err(|error| error.to_string())?;
    open.library
        .apply(&[plan.from.clone(), plan.to.clone()])
        .map_err(|error| format!("已移到 {}，但更新索引失敗：{error}", plan.to.display()))?;
    let document = open
        .library
        .document(&plan.to)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("已移到 {}，但索引中找不到它", plan.to.display()))?;
    let mut skipped: Vec<Skipped> = report
        .skipped
        .into_iter()
        .chain(plan.unreadable)
        .map(|(path, reason)| Skipped {
            path,
            reason: reason.to_string(),
        })
        .collect();
    skipped.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(Moved {
        book: Book::new(&open.entry, document),
        from: plan.from,
        updated: report
            .updated
            .into_iter()
            .map(|(path, links)| Updated { path, links })
            .collect(),
        skipped,
    })
}

pub(crate) fn set_archived(
    options: &Options,
    params: &ReadParams,
    archived: bool,
) -> Result<Archived, String> {
    let mut open = reading::open_book(
        options,
        Purpose::Write,
        &params.path,
        params.library.as_deref(),
    )?;
    let path = open.path.clone();
    guarding::check(&path, |source| tags::set_archived(source, archived))?;
    let written = tags::set_archived_in_file(&path, archived)
        .map_err(|error| retagging::explain(&path, error))?;
    if written {
        open.library
            .apply(std::slice::from_ref(&path))
            .map_err(|error| format!("已改寫 {}，但更新索引失敗：{error}", path.display()))?;
        open.document = open
            .library
            .document(&path)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("已改寫 {}，但索引中找不到它", path.display()))?;
    }
    Ok(Archived {
        book: Book::new(&open.entry, open.document),
        written,
    })
}

fn destination(open: &OpenBook, wanted: &str) -> Result<PathBuf, String> {
    let wanted = wanted.trim();
    if wanted.is_empty() {
        return Err("請給新位置（to）".to_owned());
    }
    let given = Path::new(wanted);
    let path = if given.is_absolute() {
        given.to_path_buf()
    } else {
        open.entry.root().join(wanted)
    };
    reading::refuse_links(&open.entry, &path)?;
    Ok(path)
}

#[cfg(test)]
mod tests;
