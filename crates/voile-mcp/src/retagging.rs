use std::path::Path;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use voile_core::draft::SaveError;
use voile_core::tags::{self, FieldProblem, TagError};

use crate::books::Book;
use crate::guarding;
use crate::libraries::Purpose;
use crate::options::Options;
use crate::reading;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Change {
    Add,
    Remove,
}

#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
pub(crate) struct TagParams {
    #[schemars(
        description = "文件路徑：絕對路徑（seek、catalog 回傳的 path），或相對於書庫根目錄的路徑（relative）"
    )]
    pub(crate) path: String,
    #[schemars(
        description = "path 是相對路徑時，所在書庫的名稱或根目錄；只有一個書庫有這個路徑時可省略"
    )]
    #[serde(default)]
    pub(crate) library: Option<String>,
    #[schemars(description = "標籤，例如 [\"rust\", \"筆記\"]；開頭的 # 與前後空白會去掉")]
    pub(crate) tags: Vec<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Retagged {
    #[schemars(description = "改寫後的文件資訊（tags 是文件現在的所有標籤）")]
    pub(crate) book: Book,
    #[schemars(description = "實際新增（tag_book）或移除（untag_book）的標籤")]
    pub(crate) changed: Vec<String>,
    #[schemars(description = "沒有變動的標籤：要新增的本來就有，或要移除的本來就沒有")]
    pub(crate) unchanged: Vec<String>,
    #[schemars(description = "是否改寫了檔案；沒有任何變動時為 false")]
    pub(crate) written: bool,
}

pub(crate) fn retag(
    options: &Options,
    params: &TagParams,
    change: Change,
) -> Result<Retagged, String> {
    let mut open = reading::open_book(
        options,
        Purpose::Write,
        &params.path,
        params.library.as_deref(),
    )?;
    let path = open.path.clone();
    guarding::check(&path, |source| {
        let retagged = match change {
            Change::Add => tags::add(source, &params.tags),
            Change::Remove => tags::remove(source, &params.tags),
        };
        retagged.map(|retagged| retagged.text)
    })?;
    let result = match change {
        Change::Add => tags::add_to_file(&path, &params.tags),
        Change::Remove => tags::remove_from_file(&path, &params.tags),
    }
    .map_err(|error| explain(&path, error))?;
    let written = result.text.is_some();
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
    Ok(Retagged {
        book: Book::new(&open.entry, open.document),
        changed: result.changed,
        unchanged: result.unchanged,
        written,
    })
}

pub(crate) fn explain(path: &Path, error: TagError) -> String {
    match error {
        TagError::Save(SaveError::Conflict { .. }) => format!(
            "{} 在讀取之後被其他程式修改，沒有寫入。請再呼叫一次",
            path.display()
        ),
        TagError::Save(SaveError::Missing { .. }) => {
            format!("{} 在讀取之後被刪除或移動，沒有寫入", path.display())
        }
        TagError::Unsupported { reason } => by_hand(path, "tags", reason),
        TagError::UnsupportedArchived { reason } => by_hand(path, "archived", reason),
        other => format!("{}：{other}", path.display()),
    }
}

fn by_hand(path: &Path, key: &str, reason: FieldProblem) -> String {
    format!(
        "{}：frontmatter 的 {key} {reason}，無法自動修改，請改用 edit_book 修改 frontmatter",
        path.display()
    )
}

#[cfg(test)]
mod tests;
