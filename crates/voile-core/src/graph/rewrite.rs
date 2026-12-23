use std::path::Path;

use super::dest::{Written, resolve, same_path};
use super::extract::{Link, links};
use crate::document::{Document, SourceRange};

/// 改寫連結的結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rewrite {
    /// 改寫後的完整文字；沒有改到任何連結時和原文相同。
    pub text: String,
    /// 改寫的連結數。
    pub count: usize,
}

impl Rewrite {
    /// 是否有改到任何連結。
    pub fn is_changed(&self) -> bool {
        self.count > 0
    }
}

/// 文件 `from` 被移動或改名成 `to` 時，改寫 `source`（位於 `path` 的另一份文件）中連到它的連結。
///
/// 只替換連結目標那一段文字，錨點、標題、其他內容原樣保留；路徑的寫法（相對、`/` 開頭、絕對、
/// `file:` 網址、`./` 開頭、`%` 編碼、`<...>`）沿用原本的連結。`root` 是所在書庫的根目錄，
/// 用來解讀 `/` 開頭的連結。
pub fn retarget(source: &str, path: &Path, root: Option<&Path>, from: &Path, to: &Path) -> Rewrite {
    let dir = path.parent().unwrap_or(Path::new(""));
    rewrite(source, |link, raw| {
        let resolved = resolve(&link.dest, path, root)?;
        if resolved.same_document || !same_path(&resolved.path, from) {
            return None;
        }
        Some(Written::parse(raw, root).retarget(dir, root, to, link.angled))
    })
}

/// 文件從 `from` 移動或改名成 `to` 時，改寫它本身（內容 `source`）對外的連結與圖片，
/// 讓它們在新位置仍指向原本的檔案。連到自己的連結改成新檔名。
///
/// 在新位置解讀仍指向同一個檔案的連結不改（例如同一個資料夾內改名時的相對連結、`/` 開頭的連結）。
pub fn rebase(source: &str, from: &Path, to: &Path, root: Option<&Path>) -> Rewrite {
    let new_dir = to.parent().unwrap_or(Path::new(""));
    rewrite(source, |link, raw| {
        let resolved = resolve(&link.dest, from, root)?;
        if resolved.same_document {
            return None;
        }
        let target = if same_path(&resolved.path, from) {
            to.to_path_buf()
        } else {
            resolved.path
        };
        let still = resolve(&link.dest, to, root)?;
        if same_path(&still.path, &target) {
            return None;
        }
        Some(Written::parse(raw, root).retarget(new_dir, root, &target, link.angled))
    })
}

pub(super) fn rewrite(
    source: &str,
    mut replace: impl FnMut(&Link, &str) -> Option<String>,
) -> Rewrite {
    let document = Document::new(source);
    let mut replacements: Vec<(SourceRange, String)> = Vec::new();
    for link in links(&document) {
        let Some(range) = link.dest_range else {
            continue;
        };
        let raw = &source[range.to_range()];
        if let Some(new) = replace(&link, raw)
            && new != raw
        {
            replacements.push((range, new));
        }
    }
    replacements.sort_by_key(|(range, _)| range.start);
    let count = replacements.len();
    let mut text = source.to_owned();
    for (range, new) in replacements.into_iter().rev() {
        text.replace_range(range.to_range(), &new);
    }
    Rewrite { text, count }
}
