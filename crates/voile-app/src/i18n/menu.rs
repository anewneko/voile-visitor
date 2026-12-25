use super::{Phrase, messages};

messages! {
    pub(crate) enum More {
        Tip => "更多動作與設定",
        Open => "開啟檔案…",
        Save => "儲存",
        Reload => "重新載入",
        Relocate => "改名／移動…",
        Split => "左右對照",
        EndSplit => "結束左右對照",
        Library => "書庫",
        SearchResults => "搜尋結果",
        Bookmarks => "書籤",
        Visits => "閱讀紀錄",
        Settings => "設定",
        About => "關於",
    }

    pub(crate) enum TabMenuItem {
        Close => "關閉分頁",
        CloseOthers => "關閉其他分頁",
        CloseSaved => "關閉已儲存的分頁",
        BesideRight => "在右邊對照",
        BesideLeft => "在左邊對照",
        Lock => "鎖定編輯",
        Unlock => "解除鎖定",
        AddBookmark => "加入書籤",
        RemoveBookmark => "移除書籤",
        CopyLink => "複製成 Markdown 連結",
        ShowInExplorer => "在檔案總管中顯示",
        ShowInTree => "在檔案樹中顯示",
    }

    pub(crate) enum TabNotice {
        ExplorerFailed { error: Phrase } => "無法開啟檔案總管：{error}",
        LinkCopied { link: String } => "已複製連結：{link}",
        FileGone { path: String } => "檔案已不存在：{path}",
    }

    pub(crate) enum TextMenu {
        RepairLink => "修復連結…",
        Cut => "剪下",
        Copy => "複製",
        Paste => "貼上",
        SelectAll => "全選",
        SearchSelection => "在書庫搜尋選取的文字",
        Private => "防窺",
        NotPrivate => "取消防窺",
        Bold => "粗體",
        NotBold => "取消粗體",
        Italic => "斜體",
        NotItalic => "取消斜體",
    }

    pub(crate) enum TextNotice {
        CannotPrivate =>
            "這段選取無法防窺：碰到程式碼區塊、或跨過表格儲存格等無法包起來的位置",
        PrivateHeading => "標題不能使用防窺",
        CannotStyle => "這段選取無法套用格式：會和連結、程式碼或防窺交錯",
    }
}
