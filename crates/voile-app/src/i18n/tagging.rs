use super::{Phrase, Quoted, untranslated};

untranslated! {
    pub(crate) enum Bar {
        AddTip => "新增標籤",
        FilterTip => "用這個標籤搜尋書庫",
        RemoveTip => "移除這個標籤",
        Archive => "歸檔",
        ArchiveTip => "在 frontmatter 加上 archived: true；歸檔的文件預設不出現在搜尋與標籤列表",
        Unarchive => "取消歸檔",
        UnarchiveTip => "拿掉 frontmatter 的 archived，讓文件回到搜尋與標籤列表",
    }

    pub(crate) enum Picker {
        Input => "選擇或輸入標籤",
        Empty => "還沒有任何標籤，輸入名稱後按 Enter 新增。",
        AddTyped { tags: Quoted } => "新增{tags}",
        Tag { name: String, documents: usize } => "{name}（{documents}）",
    }

    pub(crate) enum Cloud {
        Title => "標籤（不含已歸檔的文件）",
    }

    pub(crate) enum Notice {
        Added { tags: Quoted } => "已新增標籤{tags}並寫入檔案",
        AddedUnsaved { tags: Quoted } => "已新增標籤{tags}，儲存後才會寫入檔案",
        AlreadyAdded { tags: Quoted } => "已經有標籤{tags}",
        Removed { tags: Quoted } => "已移除標籤{tags}並寫入檔案",
        RemovedUnsaved { tags: Quoted } => "已移除標籤{tags}，儲存後才會寫入檔案",
        NothingToRemove { tags: Quoted } => "沒有標籤{tags}",
        Archived => "已歸檔並寫入檔案",
        ArchivedUnsaved => "已歸檔，儲存後才會寫入檔案",
        AlreadyArchived => "這份文件已經歸檔",
        Unarchived => "已取消歸檔並寫入檔案",
        UnarchivedUnsaved => "已取消歸檔，儲存後才會寫入檔案",
        NotArchived => "這份文件沒有歸檔",
        Failed { error: Phrase } => "無法修改：{error}",
    }
}
