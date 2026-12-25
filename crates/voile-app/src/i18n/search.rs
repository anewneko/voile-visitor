use super::{List, Phrase, untranslated};

untranslated! {
    pub(crate) enum Title {
        Text { text: String } => "搜尋：{text}",
        Tags { tags: List<String> } => "標籤：{tags}",
        Empty => "搜尋",
    }

    pub(crate) enum Search {
        Help =>
            "輸入詞後按 Enter。多個詞以空白分開，文件要包含全部的詞；含空白的詞用引號包住。\
             在網址列輸入不是路徑的文字，或以「?」開頭，也會在這裡搜尋。",
        Input => "輸入要搜尋的詞，按 Enter",
        Submit => "搜尋",
        Scope => "範圍",
        AllLibraries => "全部",
        Tags => "標籤",
        AddTag => "新增標籤…",
        NoLibrary => "沒有書庫可以搜尋（在「⋯」選單的「書庫」新增）",
    }

    pub(crate) enum Results {
        Searching => "搜尋中…",
        NoneTagged => "沒有找到符合這些標籤的文件。",
        NoneContaining { text: String } => "沒有找到包含「{text}」的文件。",
        Found { total: usize } => "找到 {total} 份文件",
        FoundUpdating { total: usize } => "找到 {total} 份文件（更新中…）",
        TooMany { limit: usize } => "只列出分數最高的 {limit} 份；請加上更多詞縮小範圍。",
        LibraryFailed { name: String, error: Phrase } => "書庫「{name}」無法搜尋：{error}",
    }

    pub(crate) enum Hit {
        Section { section: String } => "在「{section}」",
        Matches { count: usize } => "命中 {count} 處",
        Tags { tags: List<String> } => "標籤：{tags}",
    }
}
