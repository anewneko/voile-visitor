use std::fs;
use std::path::{Path, PathBuf};

use super::RepairError;
use crate::create::{CreateError, create_document, document_name, folder_name};
use crate::graph::GraphError;
use crate::graph::relocate::absolute;
use crate::language::Reason;
use crate::library::{Library, LibraryEntry, Registry, is_ignored, is_indexed_name};

/// 建立缺少的文件前算好的內容。用 [`create_missing`] 執行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Creation {
    /// 要建立的文件（絕對路徑）。
    pub path: PathBuf,
    /// 會一起建立的資料夾，由外到內；都已存在時是空的。
    pub folders: Vec<PathBuf>,
}

/// [`create_missing`] 的結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Created {
    /// 文件所屬的書庫。
    pub library: LibraryEntry,
    /// 建立好的空白文件。
    pub path: PathBuf,
    /// 更新書庫索引失敗時的原因；文件已經建立，之後的掃描會補上。
    pub index_problem: Option<Reason>,
}

/// 檢查能不能在 `path` 建立空白文件，並列出要一起建立的資料夾。不動任何檔案。
///
/// `path` 必須在書庫內、是書庫會收錄的位置與檔名、還不存在，而且中途不經過捷徑（實際位置可能
/// 在書庫外）。檔名原樣使用，不會補副檔名。
pub fn plan_creation(registry: &Registry, path: &Path) -> Result<Creation, RepairError> {
    let path = absolute(path)?;
    let entry = library_of(registry, &path)?;
    let unindexed = || GraphError::Unindexed { path: path.clone() };
    let relative = entry.relative(&path).unwrap_or_default();
    let name = relative.rsplit('/').next().unwrap_or_default();
    if is_ignored(&relative) || !is_indexed_name(name) {
        return Err(unindexed().into());
    }
    document_name(name).map_err(CreateError::from)?;
    if !entry.root().is_dir() {
        let folder = entry.root().to_path_buf();
        return Err(CreateError::NoFolder { folder }.into());
    }
    if entry.crosses_link(&path) {
        return Err(RepairError::Shortcut { path });
    }
    if fs::symlink_metadata(&path).is_ok() {
        return Err(GraphError::Exists { path }.into());
    }
    let mut folders = Vec::new();
    let mut at = entry.root().to_path_buf();
    let inside = relative.rsplit_once('/').map_or("", |(inside, _)| inside);
    for part in inside.split('/').filter(|part| !part.is_empty()) {
        at.push(part);
        match fs::symlink_metadata(&at) {
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => return Err(RepairError::NotFolder { path: at }),
            Err(_) => {
                folder_name(part).map_err(CreateError::from)?;
                folders.push(at.clone());
            }
        }
    }
    Ok(Creation { path, folders })
}

/// 在 `path` 建立空白文件（缺少的資料夾一起建立）並更新索引。先重做 [`plan_creation`] 的檢查，
/// 絕不覆蓋既有檔案；建立失敗時收回這次新增的資料夾。
pub fn create_missing(registry: &Registry, path: &Path) -> Result<Created, RepairError> {
    let creation = plan_creation(registry, path)?;
    let library = library_of(registry, &creation.path)?.clone();
    let made = make(&creation);
    if made.is_err() {
        for folder in creation.folders.iter().rev() {
            let _ = fs::remove_dir(folder);
        }
    }
    let path = made?;
    let indexed = Library::open(&library, &registry.index_file(&library))
        .and_then(|mut index| index.apply(std::slice::from_ref(&path)));
    Ok(Created {
        library,
        path,
        index_problem: indexed.err().map(Reason::new),
    })
}

fn make(creation: &Creation) -> Result<PathBuf, CreateError> {
    let folder = creation.path.parent().unwrap_or(Path::new(""));
    let name = creation.path.file_name().unwrap_or_default();
    fs::create_dir_all(folder).map_err(|source| CreateError::Io {
        path: folder.to_path_buf(),
        source,
    })?;
    create_document(folder, &name.to_string_lossy())
}

pub(super) fn library_of<'a>(
    registry: &'a Registry,
    path: &Path,
) -> Result<&'a LibraryEntry, GraphError> {
    registry
        .library_of(path)
        .ok_or_else(|| GraphError::NotInLibrary {
            path: path.to_path_buf(),
        })
}
