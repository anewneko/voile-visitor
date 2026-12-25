use super::{List, Phrase, counted, messages};

messages! {
    pub(crate) enum Title {
        Text { text: String } => { zh: "搜尋：{text}", en: "Search: {text}", ja: "検索：{text}" },
        Tags { tags: List<String> } => {
            zh: "標籤：{tags}",
            en: "Tags: {tags}",
            ja: "タグ：{tags}",
        },
        Empty => { zh: "搜尋", en: "Search", ja: "検索" },
    }

    pub(crate) enum Search {
        Help => {
            zh: "輸入詞後按 Enter。多個詞以空白分開，文件要包含全部的詞；含空白的詞用引號包住。\
                 在網址列輸入不是路徑的文字，或以「?」開頭，也會在這裡搜尋。",
            en: "Enter words and press Enter. Separate words with spaces. Documents must \
                 contain all of them. Put words that include spaces in quotation marks. Text in \
                 the address bar that isn't a path, or that starts with \"?\", is searched here \
                 too.",
            ja: "語句を入力して Enter を押してください。複数の語句は空白で区切り、すべてを含むド\
                 キュメントを探します。空白を含む語句は引用符で囲んでください。アドレスバーにパ\
                 ス以外の文字や「?」で始まる文字を入力したときも、ここで検索します。",
        },
        Input => {
            zh: "輸入要搜尋的詞，按 Enter",
            en: "Enter words to search for, then press Enter",
            ja: "検索する語句を入力して Enter",
        },
        Submit => { zh: "搜尋", en: "Search", ja: "検索" },
        Scope => { zh: "範圍", en: "Scope", ja: "範囲" },
        AllLibraries => { zh: "全部", en: "All", ja: "すべて" },
        Tags => { zh: "標籤", en: "Tags", ja: "タグ" },
        AddTag => { zh: "新增標籤…", en: "Add tag…", ja: "タグを追加…" },
        NoLibrary => {
            zh: "沒有書庫可以搜尋（在「⋯」選單的「書庫」新增）",
            en: "There are no libraries to search. Add one from \"Library\" in the \"⋯\" menu.",
            ja: "検索できるライブラリがありません。「⋯」メニューの「ライブラリ」から追加してくだ\
                 さい。",
        },
    }

    pub(crate) enum Results {
        Searching => { zh: "搜尋中…", en: "Searching…", ja: "検索中…" },
        NoneTagged => {
            zh: "沒有找到符合這些標籤的文件。",
            en: "No documents have these tags.",
            ja: "これらのタグに一致するドキュメントはありません。",
        },
        NoneContaining { text: String } => {
            zh: "沒有找到包含「{text}」的文件。",
            en: "No documents contain \"{text}\".",
            ja: "「{text}」を含むドキュメントはありません。",
        },
        Found { total: usize } => {
            zh: "找到 {total} 份文件",
            en: "Found {documents}" with (documents = counted(total, "document", "documents")),
            ja: "ドキュメントが {total} 件見つかりました",
        },
        FoundUpdating { total: usize } => {
            zh: "找到 {total} 份文件（更新中…）",
            en: "Found {documents} (updating…)"
                with (documents = counted(total, "document", "documents")),
            ja: "ドキュメントが {total} 件見つかりました（更新中…）",
        },
        TooMany { limit: usize } => {
            zh: "只列出分數最高的 {limit} 份；請加上更多詞縮小範圍。",
            en: "Only the {limit} best matches are shown. Add more words to narrow the search.",
            ja: "スコアの高い {limit} 件だけを表示しています。語句を追加して範囲を狭めてくださ\
                 い。",
        },
        LibraryFailed { name: String, error: Phrase } => {
            zh: "書庫「{name}」無法搜尋：{error}",
            en: "Couldn't search the library \"{name}\": {error}",
            ja: "ライブラリ「{name}」を検索できませんでした：{error}",
        },
    }

    pub(crate) enum Hit {
        Section { section: String } => {
            zh: "在「{section}」",
            en: "In \"{section}\"",
            ja: "「{section}」内",
        },
        Matches { count: usize } => {
            zh: "命中 {count} 處",
            en: "{matches}" with (matches = counted(count, "match", "matches")),
            ja: "{count} か所一致",
        },
        Tags { tags: List<String> } => {
            zh: "標籤：{tags}",
            en: "Tags: {tags}",
            ja: "タグ：{tags}",
        },
    }
}
