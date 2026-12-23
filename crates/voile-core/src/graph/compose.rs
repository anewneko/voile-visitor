use std::path::Path;

use super::dest::fresh_dest;
use crate::document::Document;
use crate::library::Metadata;
use crate::privacy::{CLOSE, OPEN};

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
/// 標題含防窺 `>!…!<` 時，最外層的一對標記保留、中間的 `!<` 跳脫，所以連結文字裡仍是防窺。
/// 純文字分不出中間的 `!<` 原本是不是跳脫，範圍和 [`crate::privacy::redact_plain`] 相同，寧可多遮。
pub(crate) fn link_text(title: &str) -> String {
    let private = title
        .find(OPEN)
        .zip(title.rfind(CLOSE))
        .filter(|(open, close)| open + OPEN.len() < *close);
    let chars: Vec<char> = title.chars().collect();
    let mut out = String::with_capacity(title.len());
    let mut at = 0;
    for (index, &c) in chars.iter().enumerate() {
        let position = at;
        at += c.len_utf8();
        let closing = private.filter(|(open, close)| {
            title[..at].ends_with(CLOSE) && (open + OPEN.len()..=close + 1).contains(&position)
        });
        let before = index.checked_sub(1).and_then(|at| chars.get(at));
        let after = chars.get(index + 1);
        let inside_word = [before, after]
            .iter()
            .all(|near| near.is_some_and(|near| near.is_alphanumeric()));
        let special = match c {
            _ if closing.is_some_and(|(_, close)| position == close + 1) => false,
            _ if closing.is_some() => true,
            '\\' | '[' | ']' | '*' | '`' | '~' => true,
            '<' | '&' => after.is_some_and(|next| !next.is_whitespace()),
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
