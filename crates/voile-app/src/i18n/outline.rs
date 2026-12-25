use super::{Phrase, counted, messages};

messages! {
    pub(crate) enum Outline {
        Title { folder: String } => {
            zh: "大綱：{folder}",
            en: "Outline: {folder}",
            ja: "アウトライン：{folder}",
        },
        Filter => {
            zh: "篩選：標題或文件名稱…",
            en: "Filter by heading or document name…",
            ja: "見出しやドキュメント名で絞り込み…",
        },
        ExpandAll => { zh: "全部展開", en: "Expand all", ja: "すべて展開" },
        CollapseAll => { zh: "全部收合", en: "Collapse all", ja: "すべて折りたたむ" },
        Expand => { zh: "展開", en: "Expand", ja: "展開" },
        Collapse => { zh: "收合", en: "Collapse", ja: "折りたたむ" },
        Loading => { zh: "讀取索引中…", en: "Reading the index…", ja: "インデックスを読み取り中…" },
        Empty => {
            zh: "這個資料夾裡沒有 Markdown 文件。",
            en: "This folder has no Markdown documents.",
            ja: "このフォルダーに Markdown ドキュメントはありません。",
        },
        TooMany { limit: usize } => {
            zh: "項目太多，只列出前 {limit} 項；請用篩選縮小範圍。",
            en: "There are too many items, so only the first {limit} are shown. Use the filter \
                 to narrow the list.",
            ja: "項目が多すぎるため、最初の {limit} 件だけを表示しています。絞り込みで範囲を狭め\
                 てください。",
        },
        Failed { error: Phrase } => {
            zh: "無法列出大綱：{error}",
            en: "Couldn't show the outline: {error}",
            ja: "アウトラインを表示できませんでした：{error}",
        },
        NotInLibrary => {
            zh: "這個資料夾不在任何書庫中（書庫可能已被移除）",
            en: "This folder isn't in any library. The library may have been removed.",
            ja: "このフォルダーはどのライブラリにもありません。ライブラリの登録が解除された可能\
                 性があります。",
        },
    }

    pub(crate) enum Count {
        All { total: usize } => {
            zh: "共 {total} 份文件",
            en: "{documents}" with (documents = counted(total, "document", "documents")),
            ja: "ドキュメント {total} 件",
        },
        NoneFound { filter: String, total: usize } => {
            zh: "沒有符合「{filter}」的標題或文件（共 {total} 份文件）",
            en: "No headings or documents match \"{filter}\" ({documents} in total)"
                with (documents = counted(total, "document", "documents")),
            ja: "「{filter}」に一致する見出しやドキュメントはありません（全 {total} 件）",
        },
        Found { shown: usize, total: usize } => {
            zh: "符合 {shown} 份文件（共 {total} 份）",
            en: "Showing {shown} of {documents}"
                with (documents = counted(total, "document", "documents")),
            ja: "ドキュメント {total} 件中 {shown} 件が一致",
        },
        AllButArchived { total: usize, archived: usize } => {
            zh: "共 {total} 份文件，另有 {archived} 份已歸檔",
            en: "{documents}, plus {archived} archived"
                with (documents = counted(total, "document", "documents")),
            ja: "ドキュメント {total} 件、ほかにアーカイブ済み {archived} 件",
        },
        NoneFoundButArchived { filter: String, total: usize, archived: usize } => {
            zh: "沒有符合「{filter}」的標題或文件（共 {total} 份文件），另有 {archived} 份已歸檔",
            en: "No headings or documents match \"{filter}\" ({documents} in total, plus \
                 {archived} archived)"
                with (documents = counted(total, "document", "documents")),
            ja: "「{filter}」に一致する見出しやドキュメントはありません（全 {total} 件、ほかにア\
                 ーカイブ済み {archived} 件）",
        },
        FoundButArchived { shown: usize, total: usize, archived: usize } => {
            zh: "符合 {shown} 份文件（共 {total} 份），另有 {archived} 份已歸檔",
            en: "Showing {shown} of {documents}, plus {archived} archived"
                with (documents = counted(total, "document", "documents")),
            ja: "ドキュメント {total} 件中 {shown} 件が一致、ほかにアーカイブ済み {archived} 件",
        },
    }
}
