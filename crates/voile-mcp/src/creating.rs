use schemars::JsonSchema;
use serde::Deserialize;
use voile_core::amend;

use crate::books::Book;
use crate::editing::Written;
use crate::libraries::{self, Purpose};
use crate::options::Options;
use crate::reading;
use crate::versions::Versions;

#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
pub(crate) struct CreateParams {
    #[schemars(description = "要放在哪個書庫：名稱（資料夾名稱）或根目錄路徑")]
    pub(crate) library: String,
    #[schemars(
        description = "相對於書庫根目錄的路徑，例如 \"整理/新文件.md\"，副檔名要是 .md 或 .markdown。\
資料夾會自動建立；已經有檔案時拒絕"
    )]
    pub(crate) relative: String,
    #[schemars(
        description = "文件的全文（Markdown）。可以用 >!…!< 包住機密內容，寫入後就讀不到原文"
    )]
    pub(crate) content: String,
}

pub(crate) fn create_book(
    options: &Options,
    versions: &Versions,
    params: &CreateParams,
) -> Result<Written, String> {
    let registry = libraries::load(options)?;
    let wanted = params.library.trim();
    if wanted.is_empty() {
        return Err("請給書庫的名稱或根目錄（library）".to_owned());
    }
    let entry = libraries::find(&registry, wanted)?.clone();
    libraries::authorize(options, &registry, &entry, Purpose::Write)?;
    let path =
        amend::new_path(entry.root(), &params.relative).map_err(|error| error.to_string())?;
    reading::refuse_links(&entry, &path)?;
    if !entry.root().is_dir() {
        return Err(format!(
            "書庫「{}」的資料夾 {} 目前無法使用，沒有建立檔案",
            entry.name(),
            entry.root().display()
        ));
    }
    let mut problems = Vec::new();
    let Some(mut library) = libraries::open(&registry, &entry, &mut problems) else {
        return Err(problems.join("\n"));
    };
    let stamp = amend::create(&path, &params.content).map_err(|error| error.to_string())?;
    let created = |reason: String| format!("已建立 {}，但{reason}", path.display());
    let document = reading::indexed(&mut library, &path).map_err(|error| created(error.clone()))?;
    Ok(Written {
        version: versions.issue(&document.path, stamp),
        book: Book::new(&entry, document),
    })
}

#[cfg(test)]
mod tests;
