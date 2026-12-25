//! 新增空白檔案與資料夾：檢查名稱並說明不能用的原因，既有的檔案絕不覆蓋、不清空。
//!
//! 名稱只檢查、不改寫；唯一的例外是檔名沒有 `.md`、`.markdown` 時補上 `.md`。

mod name;

#[cfg(test)]
mod tests;

use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::language::localized;
use crate::watch::same_path;

pub use name::{NameError, document_name, folder_name};

/// 無法新增檔案或資料夾的原因。
#[derive(Debug, Error)]
pub enum CreateError {
    /// 名稱不能用。
    #[error(transparent)]
    Name(#[from] NameError),
    /// 同名的檔案或資料夾已經存在；沒有動到它。
    #[error("「{name}」已經存在，沒有覆蓋；請換一個名稱")]
    Exists {
        /// 已經存在的名稱（含補上的副檔名）。
        name: String,
    },
    /// 要放進去的資料夾不存在。
    #[error("資料夾 {} 不存在，可能已被移動或刪除", folder.display())]
    NoFolder {
        /// 要放進去的資料夾。
        folder: PathBuf,
    },
    /// 沒有在這個資料夾寫入的權限。
    #[error("沒有權限在 {} 裡新增", folder.display())]
    Denied {
        /// 要放進去的資料夾。
        folder: PathBuf,
    },
    /// 其他讀寫錯誤。
    #[error("無法新增 {}：{source}", path.display())]
    Io {
        /// 要新增的路徑。
        path: PathBuf,
        /// 底層的 I/O 錯誤。
        source: io::Error,
    },
}

localized! {
    CreateError {
        Name(error) => { en: "{error}", ja: "{error}" },
        Exists { name } => {
            en: "\"{name}\" already exists and wasn't overwritten. Choose another name.",
            ja: "「{name}」はすでに存在するため、上書きしていません。別の名前にしてください。",
        },
        NoFolder { folder } => {
            en: "The folder {folder} doesn't exist. It may have been moved or deleted.",
            ja: "フォルダー {folder} が存在しません。移動または削除された可能性があります。",
        },
        Denied { folder } => {
            en: "You don't have permission to create items in {folder}",
            ja: "{folder} の中に作成する権限がありません",
        },
        Io { path, source } => {
            en: "Couldn't create {path}: {source}",
            ja: "{path} を作成できませんでした：{source}",
        },
    }
}

/// 在 `folder` 裡新增名為 `name` 的空白 Markdown 檔案，回傳它的路徑。
///
/// 名稱規則見 [`document_name`]。同名的檔案已存在時回傳 [`CreateError::Exists`]，不動它的內容。
pub fn create_document(folder: &Path, name: &str) -> Result<PathBuf, CreateError> {
    let name = document_name(name)?;
    let path = folder.join(&name);
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|error| explain(error, folder, name, &path))?;
    Ok(path)
}

/// 新增完整路徑為 `path` 的空白 Markdown 檔案，回傳它的路徑（可能補上了 `.md`）。
///
/// 用於系統的另存新檔對話框；規則和 [`create_document`] 相同，對話框裡選了「取代」也不會覆蓋。
pub fn create_document_at(path: &Path) -> Result<PathBuf, CreateError> {
    let name = path.file_name().ok_or(NameError::Empty)?;
    let name = name.to_str().ok_or(NameError::NotText)?;
    create_document(path.parent().unwrap_or(Path::new("")), name)
}

/// 在 `folder` 裡新增名為 `name` 的資料夾，回傳它的路徑。名稱規則見 [`folder_name`]。
pub fn create_folder(folder: &Path, name: &str) -> Result<PathBuf, CreateError> {
    let name = folder_name(name)?;
    let path = folder.join(&name);
    fs::create_dir(&path).map_err(|error| explain(error, folder, name, &path))?;
    Ok(path)
}

/// 文件 `path` 在同一個資料夾裡改名成 `name` 後的路徑。只檢查、不動檔案。
///
/// 名稱規則見 [`document_name`]。同名的檔案已存在時回傳 [`CreateError::Exists`]；只改大小寫可以。
pub fn renamed_document(path: &Path, name: &str) -> Result<PathBuf, CreateError> {
    vacant(path, document_name(name)?)
}

/// 資料夾 `path` 在同一個位置改名成 `name` 後的路徑。只檢查、不動檔案。名稱規則見 [`folder_name`]。
pub fn renamed_folder(path: &Path, name: &str) -> Result<PathBuf, CreateError> {
    vacant(path, folder_name(name)?)
}

fn vacant(path: &Path, name: String) -> Result<PathBuf, CreateError> {
    let renamed = path.with_file_name(&name);
    if !same_path(path, &renamed) && fs::symlink_metadata(&renamed).is_ok() {
        return Err(CreateError::Exists { name });
    }
    Ok(renamed)
}

fn explain(source: io::Error, folder: &Path, name: String, path: &Path) -> CreateError {
    if source.kind() == io::ErrorKind::AlreadyExists || fs::symlink_metadata(path).is_ok() {
        return CreateError::Exists { name };
    }
    let folder = folder.to_path_buf();
    match source.kind() {
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => CreateError::NoFolder { folder },
        io::ErrorKind::PermissionDenied => CreateError::Denied { folder },
        _ => CreateError::Io {
            path: path.to_path_buf(),
            source,
        },
    }
}
