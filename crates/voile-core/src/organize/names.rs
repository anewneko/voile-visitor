use std::fs;
use std::path::{Path, PathBuf};

use super::wording::Wording;
use crate::language::{Language, Localized};
use crate::library::path_key;

pub(crate) const FORBIDDEN: [char; 9] = ['\\', '/', ':', '*', '?', '"', '<', '>', '|'];
const MAX_CHARS: usize = 80;

/// 由標題文字產生檔名（不含副檔名）：去掉 `\ / : * ? " < > |` 與控制字元、前後空白、結尾的 `.`，
/// 最長 80 字；結果是空的時用 `language` 的「未命名」。
pub fn file_name_for(title: &str, language: Language) -> String {
    let cleaned: String = title
        .chars()
        .filter(|c| !FORBIDDEN.contains(c) && !c.is_control())
        .take(MAX_CHARS)
        .collect();
    let trimmed = cleaned.trim().trim_end_matches('.').trim();
    if trimmed.is_empty() {
        Wording::Untitled.localized(language)
    } else {
        trimmed.to_owned()
    }
}

/// `dir` 內名為 `stem.md` 的路徑；和磁碟上既有的檔案或 `taken` 中的路徑同名（不分大小寫）時，
/// 依序加上 `-2`、`-3`……
pub fn unique_path(dir: &Path, stem: &str, taken: &[PathBuf]) -> PathBuf {
    let used = |path: &Path| {
        fs::symlink_metadata(path).is_ok()
            || taken.iter().any(|other| path_key(other) == path_key(path))
    };
    let mut serial = 1;
    loop {
        let name = if serial == 1 {
            format!("{stem}.md")
        } else {
            format!("{stem}-{serial}.md")
        };
        let path = dir.join(name);
        if !used(&path) {
            return path;
        }
        serial += 1;
    }
}
