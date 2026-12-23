use std::path::Path;

use super::dest::fresh_dest;
use crate::document::Document;
use crate::library::Metadata;

/// 產生指向 `path` 的 Markdown 連結：`[標題](路徑)`。
///
/// 標題依序用 frontmatter 的 `title`、第一個一級標題、第一個標題、不含副檔名的檔名；`document`
/// 是文件目前的內容，讀不到時傳 `None`（用檔名）。
///
/// `root` 是文件所在書庫的根目錄：路徑寫成從根目錄起算的 `/資料夾/檔名`。不在書庫內（`None`）時
/// 寫絕對路徑（`C:/資料夾/檔名`），貼到哪裡都能由 [`crate::link::LinkTarget::resolve_in`] 解析。
/// 路徑含空白時用 `<…>` 包住，和改名、移動時改寫的連結寫法相同。
pub fn markdown_link(path: &Path, document: Option<&Document>, root: Option<&Path>) -> String {
    let title = document.and_then(title_of).unwrap_or_else(|| {
        path.file_stem().map_or_else(
            || path.display().to_string(),
            |stem| stem.to_string_lossy().into_owned(),
        )
    });
    format!("[{}]({})", link_text(&title), fresh_dest(path, root))
}

fn title_of(document: &Document) -> Option<String> {
    let first_heading = || {
        document
            .blocks()
            .iter()
            .filter_map(|block| block.heading_text())
            .find(|text| !text.trim().is_empty())
            .map(str::to_owned)
    };
    let title = Metadata::parse(document.source())
        .title
        .or_else(first_heading)?;
    let words: Vec<&str> = title.split_whitespace().collect();
    (!words.is_empty()).then(|| words.join(" "))
}

/// 把標題的純文字寫成連結文字，跳脫會被當成 Markdown 語法的字元。
///
/// 標題不能使用防窺，所以標題裡的 `>!`、`!<` 也跳脫：連結放在段落裡時照原文顯示，不會變成防窺，
/// 也不會和連結外面的標記配對。
pub(crate) fn link_text(title: &str) -> String {
    let chars: Vec<char> = title.chars().collect();
    let mut out = String::with_capacity(title.len());
    for (index, &c) in chars.iter().enumerate() {
        let before = index.checked_sub(1).and_then(|at| chars.get(at));
        let after = chars.get(index + 1);
        let inside_word = [before, after]
            .iter()
            .all(|near| near.is_some_and(|near| near.is_alphanumeric()));
        let special = match c {
            '\\' | '[' | ']' | '*' | '`' | '~' => true,
            '<' | '&' => after.is_some_and(|next| !next.is_whitespace()),
            '>' => after == Some(&'!'),
            '!' => after == Some(&'<'),
            '_' => !inside_word,
            _ => false,
        };
        if special {
            out.push('\\');
        }
        out.push(c);
    }
    out
}
