use super::{Phrase, untranslated};

untranslated! {
    pub(crate) enum AccessMark {
        Label => "AI",
        ReadOnlyTip => "AI 可以經 MCP 讀取這個書庫，不能修改",
        EditableTip => "AI 可以經 MCP 讀取和修改這個書庫",
    }

    pub(crate) enum AccessSwitch {
        Label => "AI 權限",
        HiddenTip => "AI 透過 MCP 查不到這個書庫",
        ReadOnlyTip => "AI 可以搜尋和讀取，不能修改",
        EditableTip => "AI 可以讀取，也可以修改內文、新增文件、貼標籤、移動和歸檔",
        Note =>
            "「AI 權限」決定 AI 透過 MCP 能對書庫做什麼，改了立即生效，不影響你自己的操作。\
             它只管 MCP：AI 如果能直接開啟資料夾裡的檔案，仍然讀得到、改得了。",
    }

    pub(crate) enum Page {
        Intro =>
            "新增書庫後，會掃描資料夾中所有的 Markdown 文件（.md、.markdown）並建立索引，\
             供搜尋、標籤等功能使用。不會搬動或改寫原檔；資料夾內的變動會自動反映。",
        Rules =>
            "以「.」開頭的檔案與資料夾、node_modules 不收錄；不跟進捷徑（符號連結）。\
             彼此包含的資料夾不能同時新增為書庫。",
        Empty => "還沒有書庫。按「新增書庫…」選一個資料夾。",
        Add => "新增書庫…",
        SearchInput => "搜尋書庫…",
        Search => "搜尋",
        Rescan => "重新掃描",
        RescanTip => "清空這個書庫的索引後重新讀取所有文件（索引有問題時也用這個修復）",
        Remove => "移除",
        RemoveTip => "從書庫清單移除並刪除索引；資料夾內的檔案不受影響",
        FolderPicker => "選擇要新增為書庫的資料夾",
    }

    pub(crate) enum Summary {
        Title => "書庫",
        Empty => "還沒有書庫。新增書庫後，其中的文件會建立索引。",
        Manage => "管理書庫…",
    }

    pub(crate) enum Count {
        Documents { count: usize } => "文件 {count} 份",
        WithArchived { count: usize, archived: usize } =>
            "文件 {count} 份（已歸檔 {archived} 份）",
        Unknown => "文件數尚未得知",
    }

    pub(crate) enum State {
        Opening => "準備中…",
        Scanning { done: usize, total: usize } => "掃描中 {done}／{total}",
        Ready => "已就緒",
        Unavailable => "無法存取",
        UnavailableBecause { error: Phrase } => "無法存取（保留上次的索引）：{error}",
        Failed => "無法建立索引",
        FailedBecause { error: Phrase } => "無法建立索引：{error}",
    }

    pub(crate) enum Removal {
        Title => "移除書庫",
        Question { name: String } => "要移除書庫「{name}」嗎？",
        Note => "只從書庫清單移除並刪除索引，資料夾裡的檔案不受影響。",
    }

    pub(crate) enum Notice {
        ListUnreadable { error: Phrase } => "書庫清單無法讀取：{error}",
        Added { name: String } => "已新增書庫「{name}」，開始掃描",
        NotAdded { error: Phrase } => "無法新增書庫：{error}",
        Rescanning { name: String } => "開始重新掃描書庫「{name}」",
        Removed { name: String } => "已移除書庫「{name}」（資料夾內的檔案不受影響）",
        NotRemoved { error: Phrase } => "無法移除書庫：{error}",
        IndexRebuilt { name: String } => "書庫「{name}」的索引已損毀，已重新建立",
        IndexFailed { name: String, error: Phrase } => "書庫「{name}」無法建立索引：{error}",
        AccessChanged { name: String, access: Phrase } => "書庫「{name}」的 AI 權限是「{access}」",
        AccessGone => "這個書庫已經不在清單中，沒有變更 AI 權限",
        AccessNotChanged { error: Phrase } => "無法變更 AI 權限，維持原本的設定：{error}",
    }
}
