use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use voile_core::amend::{self, AmendError};

use crate::books::Book;
use crate::libraries::Purpose;
use crate::options::Options;
use crate::reading;
use crate::versions::Versions;

const STALE: &str = "version 不是這份文件目前的版本，沒有寫入：文件在讀取之後被修改過，或這個代碼不是這份文件的。\
請用 read_book 重新讀取，確認內容後用新的 version 再改一次";

#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
pub(crate) struct EditParams {
    #[schemars(
        description = "文件路徑：絕對路徑（seek、catalog 回傳的 path），或相對於書庫根目錄的路徑（relative）"
    )]
    pub(crate) path: String,
    #[schemars(
        description = "path 是相對路徑時，所在書庫的名稱或根目錄；只有一個書庫有這個路徑時可省略"
    )]
    #[serde(default)]
    pub(crate) library: Option<String>,
    #[schemars(
        description = "要換掉的文字，和 read_book 回傳的全文完全相同，而且只出現一次（不夠獨特時多包含前後的文字）。\
不能包含「（已遮蔽）」。換行格式不同沒關係"
    )]
    pub(crate) old_text: String,
    #[schemars(description = "換成這段文字；空字串代表刪除。不能加入防窺標記 >!…!<")]
    pub(crate) new_text: String,
    #[schemars(description = "read_book 或上一次修改回傳的 version")]
    pub(crate) version: String,
}

#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
pub(crate) struct InsertParams {
    #[schemars(
        description = "文件路徑：絕對路徑（seek、catalog 回傳的 path），或相對於書庫根目錄的路徑（relative）"
    )]
    pub(crate) path: String,
    #[schemars(
        description = "path 是相對路徑時，所在書庫的名稱或根目錄；只有一個書庫有這個路徑時可省略"
    )]
    #[serde(default)]
    pub(crate) library: Option<String>,
    #[schemars(
        description = "章節的標題文字，例如「安裝」或「## 安裝」；有同名的章節時用錨點，例如「#安裝-1」"
    )]
    pub(crate) section: String,
    #[schemars(
        description = "要加入的 Markdown，放在這一節（含子章節）的最後，前後自動空一行。不能加入防窺標記 >!…!<"
    )]
    pub(crate) text: String,
    #[schemars(description = "read_book 或上一次修改回傳的 version")]
    pub(crate) version: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Written {
    #[schemars(description = "寫入後的文件資訊")]
    pub(crate) book: Book,
    #[schemars(description = "寫入後的版本；接著修改同一份文件時用這個，不必重新讀取")]
    pub(crate) version: String,
}

pub(crate) fn edit_book(
    options: &Options,
    versions: &Versions,
    params: &EditParams,
) -> Result<Written, String> {
    let target = Target {
        path: &params.path,
        library: params.library.as_deref(),
        version: &params.version,
    };
    target.change(options, versions, |source| {
        amend::replace_text(source, &params.old_text, &params.new_text)
    })
}

pub(crate) fn insert_section(
    options: &Options,
    versions: &Versions,
    params: &InsertParams,
) -> Result<Written, String> {
    let target = Target {
        path: &params.path,
        library: params.library.as_deref(),
        version: &params.version,
    };
    target.change(options, versions, |source| {
        amend::append_to_section(source, &params.section, &params.text)
    })
}

struct Target<'a> {
    path: &'a str,
    library: Option<&'a str>,
    version: &'a str,
}

impl Target<'_> {
    fn change(
        &self,
        options: &Options,
        versions: &Versions,
        change: impl FnOnce(&str) -> Result<String, AmendError>,
    ) -> Result<Written, String> {
        let mut open = reading::open_book(options, Purpose::Write, self.path, self.library)?;
        let base = versions
            .find(self.version, &open.document.path)
            .ok_or(STALE)?;
        let current = amend::read(&open.path).map_err(|error| error.to_string())?;
        if current.stamp != base {
            return Err(STALE.to_owned());
        }
        let text = change(&current.text).map_err(|error| error.to_string())?;
        let stamp = amend::write(&open.path, &text, base).map_err(|error| match error {
            AmendError::Changed => STALE.to_owned(),
            other => other.to_string(),
        })?;
        open.reload()
            .map_err(|error| format!("已改寫 {}，但{error}", open.path.display()))?;
        Ok(Written {
            version: versions.issue(&open.document.path, stamp),
            book: Book::new(&open.entry, open.document),
        })
    }
}

#[cfg(test)]
mod tests;
