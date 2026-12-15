use std::path::{Path, PathBuf};

use super::decode::{decode_or_keep, percent_decode};
use super::path::normalize;

const EXTERNAL_SCHEMES: [&str; 3] = ["http", "https", "mailto"];

/// 連結目標：點擊連結或在網址列輸入後要去的地方。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkTarget {
    /// 交給系統預設程式開啟的網址（`http`、`https`、`mailto`），字串保持原樣。
    External(String),
    /// 其他 scheme 的網址。基於安全不開啟，只提示使用者。
    Unsupported(String),
    /// 同一份文件。`anchor` 是解碼後的錨點；`None` 表示文件本身（例如空連結）。
    SameDocument {
        /// 解碼後的錨點（不含 `#`）。
        anchor: Option<String>,
    },
    /// 本機檔案（不一定存在）。
    File {
        /// 整理過的路徑：相對路徑已接在基準目錄之後。
        path: PathBuf,
        /// 解碼後的錨點（不含 `#`）。
        anchor: Option<String>,
    },
}

impl LinkTarget {
    /// 解析連結字串，相對路徑以 `base_dir`（目前文件所在的目錄）為基準。
    ///
    /// 路徑先嘗試 `%` 解碼；解碼後的檔案不存在、而原字串的檔案存在時，改用原字串。
    /// 兩者都不存在時回傳解碼後的路徑，讓呼叫端顯示「找不到」。
    pub fn resolve(raw: &str, base_dir: &Path) -> Self {
        Self::resolve_with(raw, base_dir, Path::exists)
    }

    /// 同 [`LinkTarget::resolve`]，但由 `exists` 判斷檔案是否存在（測試或虛擬檔案系統用）。
    pub fn resolve_with(raw: &str, base_dir: &Path, exists: impl Fn(&Path) -> bool) -> Self {
        Self::resolve_in_with(raw, base_dir, None, exists)
    }

    /// 解析文件中的連結：同 [`LinkTarget::resolve`]，但以 `/` 開頭的路徑（例如 `/x.md`）指向
    /// `root`（文件所在書庫的根目錄）。`root` 為 `None`（不在任何書庫內）時指向磁碟根目錄。
    /// `file:` 網址一律是磁碟上的絕對路徑。
    pub fn resolve_in(raw: &str, base_dir: &Path, root: Option<&Path>) -> Self {
        Self::resolve_in_with(raw, base_dir, root, Path::exists)
    }

    /// 同 [`LinkTarget::resolve_in`]，但由 `exists` 判斷檔案是否存在。
    pub fn resolve_in_with(
        raw: &str,
        base_dir: &Path,
        root: Option<&Path>,
        exists: impl Fn(&Path) -> bool,
    ) -> Self {
        let text = strip_angle_brackets(raw.trim());
        if text.is_empty() {
            return Self::SameDocument { anchor: None };
        }
        if let Some(fragment) = text.strip_prefix('#') {
            return Self::SameDocument {
                anchor: decode_anchor(fragment),
            };
        }
        let mut root = root;
        let text = match scheme_of(text) {
            Some(scheme) if scheme.eq_ignore_ascii_case("file") => {
                root = None;
                file_url_path(text)
            }
            Some(scheme)
                if EXTERNAL_SCHEMES
                    .iter()
                    .any(|known| known.eq_ignore_ascii_case(scheme)) =>
            {
                return Self::External(text.to_owned());
            }
            Some(_) => return Self::Unsupported(text.to_owned()),
            None => text,
        };
        let (path_text, fragment) = match text.split_once('#') {
            Some((path, fragment)) => (path, Some(fragment)),
            None => (text, None),
        };
        let (path_text, base_dir) = match (root, strip_root_slash(path_text)) {
            (Some(root), Some(inside)) => (inside, root),
            _ => (path_text, base_dir),
        };
        Self::File {
            path: choose_path(path_text, base_dir, exists),
            anchor: fragment.and_then(decode_anchor),
        }
    }
}

fn strip_angle_brackets(text: &str) -> &str {
    text.strip_prefix('<')
        .and_then(|inner| inner.strip_suffix('>'))
        .map_or(text, str::trim)
}

fn strip_root_slash(path_text: &str) -> Option<&str> {
    let rest = path_text.strip_prefix(['/', '\\'])?;
    (!rest.starts_with(['/', '\\'])).then_some(rest)
}

fn scheme_of(text: &str) -> Option<&str> {
    let (scheme, _) = text.split_once(':')?;
    let mut chars = scheme.chars();
    let starts_with_letter = chars.next().is_some_and(|c| c.is_ascii_alphabetic());
    let valid = starts_with_letter
        && scheme.len() >= 2
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    valid.then_some(scheme)
}

fn file_url_path(text: &str) -> &str {
    let rest = &text["file:".len()..];
    let rest = rest.strip_prefix("//").map_or(rest, |after| {
        after.strip_prefix("localhost").unwrap_or(after)
    });
    let is_drive_path = rest.len() > 2
        && rest.starts_with('/')
        && rest[1..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic())
        && rest[2..].starts_with(':');
    if is_drive_path { &rest[1..] } else { rest }
}

fn choose_path(path_text: &str, base_dir: &Path, exists: impl Fn(&Path) -> bool) -> PathBuf {
    let raw = normalize(&base_dir.join(path_text));
    let Some(decoded) = percent_decode(path_text).map(|text| normalize(&base_dir.join(text)))
    else {
        return raw;
    };
    if !exists(&decoded) && exists(&raw) {
        raw
    } else {
        decoded
    }
}

fn decode_anchor(fragment: &str) -> Option<String> {
    let decoded = decode_or_keep(fragment);
    (!decoded.is_empty()).then_some(decoded)
}
