use std::fs;
use std::path::Path;

use super::{Change, Retagged, TagError, retag};
use crate::draft::{ContentHash, save};

/// 在檔案的 frontmatter 加上標籤，有變動時寫回檔案。
///
/// 寫入方式和存檔相同：寫暫存檔再改名；寫入前比對檔案內容，讀取之後被其他程式改過時回傳
/// [`TagError::Save`]（[`crate::draft::SaveError::Conflict`]），不覆蓋。沒有任何變動時不寫入。
pub fn add_to_file(path: &Path, tags: &[String]) -> Result<Retagged, TagError> {
    retag_file(path, tags, Change::Add)
}

/// 從檔案的 frontmatter 移除標籤，有變動時寫回檔案。寫入方式同 [`add_to_file`]。
pub fn remove_from_file(path: &Path, tags: &[String]) -> Result<Retagged, TagError> {
    retag_file(path, tags, Change::Remove)
}

fn retag_file(path: &Path, tags: &[String], change: Change) -> Result<Retagged, TagError> {
    let (source, base) = read(path)?;
    let retagged = retag(&source, tags, change)?;
    write(path, &retagged, base)?;
    Ok(retagged)
}

pub(super) fn read(path: &Path) -> Result<(String, ContentHash), TagError> {
    let bytes = fs::read(path).map_err(|source| TagError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    let base = ContentHash::of(&bytes);
    let source = String::from_utf8(bytes).map_err(|_| TagError::NotUtf8 {
        path: path.to_path_buf(),
    })?;
    Ok((source, base))
}

pub(super) fn write(path: &Path, retagged: &Retagged, base: ContentHash) -> Result<(), TagError> {
    if let Some(text) = &retagged.text {
        save(path, text, base)?;
    }
    Ok(())
}
