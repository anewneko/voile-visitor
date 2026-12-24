use super::{Phrase, messages};

messages! {
    pub(crate) enum Tree {
        Title => "書庫",
        ToggleTip => "顯示或隱藏書庫檔案樹（Ctrl+B）",
        Empty => "還沒有書庫。新增書庫後，這裡會列出其中的 Markdown 文件。",
        NoDocuments => "沒有 Markdown 文件",
        Opening => "讀取索引中…",
        Scanning { done: usize, total: usize } => "掃描中 {done}／{total}",
        Listing => "整理清單中…",
        CannotList { error: Phrase } => "無法列出文件：{error}",
    }

    pub(crate) enum TreeMenuItem {
        Search => "在這個書庫搜尋…",
        Outline => "大綱",
        CollapseAll => "全部收合",
        Rescan => "重新掃描",
        RemoveLibrary => "移除書庫…",
        AddLibrary => "新增書庫…",
        ManageLibraries => "管理書庫…",
        Rename => "重新命名…",
        Delete => "刪除…",
        NewFile => "新增檔案…",
        NewFolder => "新增資料夾…",
    }

    pub(crate) enum Notice {
        FolderCreated { path: String } => "已新增資料夾：{path}",
        OpenedInBackground { path: String } => "已在背景分頁開啟：{path}",
        NotInTree => "檔案樹裡還沒有這份文件（書庫可能還在掃描，或不收錄這種檔案）",
    }
}
