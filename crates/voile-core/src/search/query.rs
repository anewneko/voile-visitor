use crate::library::Scope;

/// 一次檢索的條件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchQuery {
    /// 使用者輸入的文字，以空白分成多個詞（見 [`terms`]），文件要包含全部的詞。
    pub text: String,
    /// 搜尋全部書庫或其中一個。
    pub scope: Scope,
    /// 文件的 frontmatter 必須有這些標籤（全部都要有；不分大小寫，篩選 `a` 也符合下層標籤 `a/b`）。
    pub tags: Vec<String>,
    /// 是否也列出已歸檔的文件（預設不列出）。
    pub include_archived: bool,
}

impl SearchQuery {
    /// 在全部書庫中搜尋 `text`，不限標籤，不含已歸檔的文件。
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            scope: Scope::All,
            tags: Vec::new(),
            include_archived: false,
        }
    }

    /// 查詢文字分出的詞。
    pub fn terms(&self) -> Vec<String> {
        terms(&self.text)
    }

    /// 沒有任何條件（沒有詞也沒有標籤）。
    pub fn is_empty(&self) -> bool {
        self.terms().is_empty() && self.tags.is_empty()
    }
}

/// 把查詢文字分成詞：以空白（含全形空白）分開；雙引號（`"` 或 `「」`）包住的部分是一個詞，
/// 可以含空白。英文不分大小寫，重複的詞只留一個。
pub fn terms(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut closing: Option<char> = None;
    let push = |word: &mut String, found: &mut Vec<String>| {
        let trimmed = word.trim();
        if !trimmed.is_empty()
            && !found
                .iter()
                .any(|known| known.eq_ignore_ascii_case(trimmed))
        {
            found.push(trimmed.to_owned());
        }
        word.clear();
    };
    for ch in text.chars() {
        match closing {
            Some(end) if ch == end => {
                push(&mut current, &mut found);
                closing = None;
            }
            None if ch == '"' || ch == '「' => {
                push(&mut current, &mut found);
                closing = Some(if ch == '"' { '"' } else { '」' });
            }
            None if ch.is_whitespace() => push(&mut current, &mut found),
            _ => current.push(ch),
        }
    }
    push(&mut current, &mut found);
    found
}
