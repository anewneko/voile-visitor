use super::{List, Phrase, untranslated};

untranslated! {
    pub(crate) enum Panel {
        SelectAll => "全選目前結果",
        Clear => "清除選取",
        Selected { count: usize } => "已選 {count} 份",
        SelectedOutside { count: usize, outside: usize } =>
            "已選 {count} 份（其中 {outside} 份不在目前結果）",
        Actions => "對已選的文件",
        AddTags => "新增標籤…",
        RemoveTags => "移除標籤…",
        Archive => "歸檔",
        Unarchive => "取消歸檔",
        Replace => "取代文字…",
        Merge => "合併…",
        Running => "處理中…",
        AddTagsInput => "要新增的標籤，按 Enter",
        RemoveTagsInput => "要移除的標籤，按 Enter",
        TagsNote => "多個標籤以空白、逗號或頓號分開；含空白的標籤用引號包住。",
        ExistingTags => "已選文件的標籤",
        NoTags => "（沒有標籤）",
        Tag { tag: String, count: usize } => "{tag}（{count}）",
    }

    pub(crate) enum Confirm {
        AddTags { count: usize, tags: List<String> } => "對 {count} 份文件新增標籤「{tags}」？",
        RemoveTags { count: usize, tags: List<String> } => "從 {count} 份文件移除標籤「{tags}」？",
        Archive { count: usize } => "將 {count} 份文件歸檔？",
        Unarchive { count: usize } => "將 {count} 份文件取消歸檔？",
        Replace { count: usize, find: String, with: String, occurrences: usize } =>
            "在 {count} 份文件中把「{find}」取代為「{with}」（共 {occurrences} 處）？",
        NoUndo => "這個操作會直接寫入檔案，無法用 Ctrl+Z 復原。",
        Held { count: usize } => "其中 {count} 份有未存的變更或草稿，會跳過（請先儲存或捨棄）。",
        Submit => "確定",
    }

    pub(crate) enum Replace {
        Find => "尋找",
        With => "取代為（可以留空）",
        Note => "完全相符、區分大小寫（不是正規表示式）；frontmatter 內的文字不會被取代。",
        Preview => "預覽",
        Loading => "預覽中…",
        Failed { error: Phrase } => "無法預覽取代：{error}",
        Nothing => "已選的文件中沒有找到這段文字。",
        Unmatched { count: usize } => "另有 {count} 份沒有命中。",
        Held => "有未存的變更或草稿，不會取代（請先儲存或捨棄）",
        Submit { documents: usize, occurrences: usize } =>
            "取代 {documents} 份文件中的 {occurrences} 處…",
        Matches { name: String, count: usize } => "{name}　命中 {count} 處",
        MoreMatches { count: usize } => "…還有 {count} 處",
        ChangeStart => "［",
        ChangeEnd => "］",
        Removed => "（刪除）",
        Document { title: String, place: String } => "{title}（{place}）",
    }

    pub(crate) enum Outcome {
        AddedTags { counts: List<Count> } => "新增標籤：{counts}",
        RemovedTags { counts: List<Count> } => "移除標籤：{counts}",
        Archived { counts: List<Count> } => "歸檔：{counts}",
        Unarchived { counts: List<Count> } => "取消歸檔：{counts}",
        Replaced { counts: List<Count> } => "取代文字：{counts}",
        CannotAddTags { error: Phrase } => "無法新增標籤：{error}",
        CannotRemoveTags { error: Phrase } => "無法移除標籤：{error}",
        CannotArchive { error: Phrase } => "無法歸檔：{error}",
        CannotUnarchive { error: Phrase } => "無法取消歸檔：{error}",
        CannotReplace { error: Phrase } => "無法取代文字：{error}",
        SkippedDocument { name: String, reason: Phrase } => "跳過 {name}：{reason}",
        Dismiss => "關閉",
    }

    pub(crate) enum Count {
        Changed { documents: usize } => "成功 {documents} 份",
        Replaced { documents: usize, occurrences: usize } =>
            "成功 {documents} 份（共 {occurrences} 處）",
        Unchanged { documents: usize } => "沒有變動 {documents} 份",
        Skipped { documents: usize } => "跳過 {documents} 份",
    }
}
