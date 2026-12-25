use thiserror::Error;

use crate::language::localized;
use crate::library::{is_indexed_name, is_skipped_dir};
use crate::organize::FORBIDDEN;

const MAX_UNITS: usize = 255;
const DEFAULT_EXTENSION: &str = ".md";
const DEVICES: [&str; 6] = ["con", "prn", "aux", "nul", "conin$", "conout$"];
const PORTS: [&str; 2] = ["com", "lpt"];

/// 檔案或資料夾名稱不能用的原因。
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum NameError {
    /// 沒有輸入，或只有空白。
    #[error("請輸入名稱")]
    Empty,
    /// 名稱不是有效的文字（檔案系統給的路徑才會發生）。
    #[error("名稱含有無法辨識的字元")]
    NotText,
    /// 含有路徑分隔符號。
    #[error("這裡只能輸入名稱，不能輸入路徑：名稱不能包含「{0}」")]
    Separator(char),
    /// 含有檔案系統不接受的字元。
    #[error("名稱不能包含「{0}」")]
    Forbidden(char),
    /// 含有 Tab、換行等控制字元。
    #[error("名稱不能包含 Tab、換行等控制字元")]
    Control,
    /// 開頭或結尾是空白。
    #[error("名稱的開頭和結尾不能是空白")]
    EdgeSpace,
    /// 以 `.` 開頭，書庫不收錄。
    #[error("名稱不能以「.」開頭（書庫不收錄這種名稱）")]
    Hidden,
    /// 以 `.` 結尾，Windows 會悄悄去掉。
    #[error("名稱不能以「.」結尾")]
    TrailingDot,
    /// Windows 保留給裝置的名稱，例如 `CON`、`COM1`。
    #[error("「{0}」是 Windows 保留的名稱，不能使用")]
    Reserved(String),
    /// 書庫掃描時跳過的資料夾名稱，例如 `node_modules`。
    #[error("書庫不收錄名為「{0}」的資料夾，請換一個名稱")]
    Skipped(String),
    /// 超過檔案系統的長度上限。
    #[error("名稱太長（含副檔名最多 {MAX_UNITS} 個字）")]
    TooLong,
}

localized! {
    NameError {
        Empty => { en: "Enter a name", ja: "名前を入力してください" },
        NotText => {
            en: "The name contains characters that can't be recognized",
            ja: "名前に認識できない文字が含まれています",
        },
        Separator(found) => {
            en: "Enter only a name, not a path. A name can't contain \"{found}\".",
            ja: "ここに入力できるのは名前だけで、パスは入力できません。名前に「{found}」は使え\
                 ません。",
        },
        Forbidden(found) => {
            en: "This character can't be used in a name: {found}",
            ja: "名前に「{found}」は使えません",
        },
        Control => {
            en: "The name can't contain control characters, such as tabs or line breaks",
            ja: "名前にタブや改行などの制御文字は使えません",
        },
        EdgeSpace => {
            en: "The name can't start or end with a space",
            ja: "名前の先頭と末尾に空白は使えません",
        },
        Hidden => {
            en: "The name can't start with \".\" (libraries skip names like that)",
            ja: "「.」で始まる名前は使えません（ライブラリの対象外です）",
        },
        TrailingDot => { en: "The name can't end with \".\"", ja: "名前の末尾に「.」は使えません" },
        Reserved(name) => {
            en: "\"{name}\" is reserved by Windows and can't be used as a name",
            ja: "「{name}」は Windows の予約名のため使えません",
        },
        Skipped(name) => {
            en: "Libraries skip folders named \"{name}\". Choose another name.",
            ja: "「{name}」という名前のフォルダーはライブラリの対象外です。別の名前にしてくださ\
                 い。",
        },
        TooLong => {
            en: "The name is too long (at most {MAX_UNITS} characters, including the extension)",
            ja: "名前が長すぎます（拡張子を含めて最大 {MAX_UNITS} 文字）",
        },
    }
}

/// 檢查使用者輸入的檔名；沒有 `.md`、`.markdown`（不分大小寫）時補上 `.md`，其餘原樣回傳。
pub fn document_name(input: &str) -> Result<String, NameError> {
    check(input)?;
    let name = if is_indexed_name(input) {
        input.to_owned()
    } else {
        format!("{input}{DEFAULT_EXTENSION}")
    };
    within_limit(name)
}

/// 檢查使用者輸入的資料夾名稱，原樣回傳。書庫掃描時會跳過的名稱也不能用。
pub fn folder_name(input: &str) -> Result<String, NameError> {
    check(input)?;
    if is_skipped_dir(&input.to_lowercase()) {
        return Err(NameError::Skipped(input.to_owned()));
    }
    within_limit(input.to_owned())
}

fn check(input: &str) -> Result<(), NameError> {
    if input.trim().is_empty() {
        return Err(NameError::Empty);
    }
    if input.chars().any(char::is_control) {
        return Err(NameError::Control);
    }
    if let Some(found) = input.chars().find(|c| FORBIDDEN.contains(c)) {
        return Err(match found {
            '/' | '\\' => NameError::Separator(found),
            _ => NameError::Forbidden(found),
        });
    }
    if input.starts_with(char::is_whitespace) || input.ends_with(char::is_whitespace) {
        return Err(NameError::EdgeSpace);
    }
    if input.starts_with('.') {
        return Err(NameError::Hidden);
    }
    if input.ends_with('.') {
        return Err(NameError::TrailingDot);
    }
    let stem = input.split('.').next().unwrap_or(input).trim_end();
    if is_reserved(stem) {
        return Err(NameError::Reserved(stem.to_owned()));
    }
    Ok(())
}

fn is_reserved(stem: &str) -> bool {
    let stem = stem.to_lowercase();
    let numbered = |port: &str| {
        stem.strip_prefix(port)
            .is_some_and(|number| matches!(number, "¹" | "²" | "³") || is_port_number(number))
    };
    DEVICES.contains(&stem.as_str()) || PORTS.into_iter().any(numbered)
}

fn is_port_number(text: &str) -> bool {
    matches!(text.as_bytes(), [b'1'..=b'9'])
}

fn within_limit(name: String) -> Result<String, NameError> {
    if name.encode_utf16().count() > MAX_UNITS {
        Err(NameError::TooLong)
    } else {
        Ok(name)
    }
}
