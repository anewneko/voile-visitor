use super::{Phrase, untranslated};

untranslated! {
    pub(crate) enum Outline {
        Title { folder: String } => "大綱：{folder}",
        Filter => "篩選：標題或文件名稱…",
        ExpandAll => "全部展開",
        CollapseAll => "全部收合",
        Expand => "展開",
        Collapse => "收合",
        Loading => "讀取索引中…",
        Empty => "這個資料夾裡沒有 Markdown 文件。",
        TooMany { limit: usize } => "項目太多，只列出前 {limit} 項；請用篩選縮小範圍。",
        Failed { error: Phrase } => "無法列出大綱：{error}",
        NotInLibrary => "這個資料夾不在任何書庫中（書庫可能已被移除）",
    }

    pub(crate) enum Count {
        All { total: usize } => "共 {total} 份文件",
        NoneFound { filter: String, total: usize } =>
            "沒有符合「{filter}」的標題或文件（共 {total} 份文件）",
        Found { shown: usize, total: usize } => "符合 {shown} 份文件（共 {total} 份）",
        AllButArchived { total: usize, archived: usize } =>
            "共 {total} 份文件，另有 {archived} 份已歸檔",
        NoneFoundButArchived { filter: String, total: usize, archived: usize } =>
            "沒有符合「{filter}」的標題或文件（共 {total} 份文件），另有 {archived} 份已歸檔",
        FoundButArchived { shown: usize, total: usize, archived: usize } =>
            "符合 {shown} 份文件（共 {total} 份），另有 {archived} 份已歸檔",
    }
}
