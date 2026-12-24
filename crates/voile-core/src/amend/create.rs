use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use super::AmendError;
use super::file::{Stamp, stamp_of};
use crate::create::{document_name, folder_name};
use crate::document::Document;
use crate::library::is_indexed_name;
use crate::privacy::{CLOSE, OPEN, REDACTED, count_exposed};

/// 書庫根目錄 `root` 底下的新文件 `relative` 的完整路徑。只檢查名稱，不碰檔案系統。
///
/// `relative` 以 `/` 或 `\` 分隔，不能是絕對路徑、不能有 `..`，每一層都必須是書庫會收錄的名稱，
/// 副檔名必須是 `.md` 或 `.markdown`（不自動補）。
pub fn new_path(root: &Path, relative: &str) -> Result<PathBuf, AmendError> {
    let bad = |reason: &str| AmendError::BadPath {
        relative: relative.to_owned(),
        reason: reason.to_owned(),
    };
    let mut parts: Vec<&str> = relative.split(['/', '\\']).collect();
    if parts.contains(&"..") {
        return Err(bad("路徑不能包含「..」"));
    }
    let name = parts.pop().unwrap_or_default();
    let mut path = root.to_path_buf();
    for part in parts {
        let folder = folder_name(part).map_err(|error| AmendError::bad_name(relative, &error))?;
        path.push(folder);
    }
    document_name(name).map_err(|error| AmendError::bad_name(relative, &error))?;
    if !is_indexed_name(name) {
        return Err(bad("副檔名必須是 .md 或 .markdown"));
    }
    path.push(name);
    Ok(path)
}

/// 建立內容是 `content` 的新文件，需要的資料夾會自動建立，回傳它的版本。已經有檔案時拒絕，絕不覆蓋。
///
/// 內容可以含防窺；有沒有生效的防窺，或含有遮蔽後的文字時拒絕。
pub fn create(path: &Path, content: &str) -> Result<Stamp, AmendError> {
    if content.contains(&[OPEN, REDACTED, CLOSE].concat()) {
        return Err(AmendError::MaskedContent);
    }
    let exposed = count_exposed(&Document::new(content));
    if exposed > 0 {
        return Err(AmendError::Exposed(exposed));
    }
    let explain = |source: io::Error| {
        if source.kind() == io::ErrorKind::AlreadyExists || fs::symlink_metadata(path).is_ok() {
            AmendError::Exists {
                path: path.to_path_buf(),
            }
        } else {
            AmendError::Write {
                path: path.to_path_buf(),
                source,
            }
        }
    };
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(|source| AmendError::Write {
            path: folder.to_path_buf(),
            source,
        })?;
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(explain)?;
    let written = file
        .write_all(content.as_bytes())
        .and_then(|()| file.sync_all());
    drop(file);
    if let Err(source) = written {
        let _ = fs::remove_file(path);
        return Err(AmendError::Write {
            path: path.to_path_buf(),
            source,
        });
    }
    Ok(stamp_of(path, content))
}
