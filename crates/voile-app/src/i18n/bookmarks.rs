use super::{Phrase, untranslated};

untranslated! {
    pub(crate) enum Title {
        Bookmarks => "書籤",
        Visits => "閱讀紀錄",
    }

    pub(crate) enum Button {
        AddTip => "把這份文件加入書籤，記下目前的章節（Ctrl+D）",
        RemoveTip => "移除這份文件的書籤（Ctrl+D）",
    }

    pub(crate) enum Page {
        Filter => "篩選：名稱、章節或路徑…",
        NoBookmarks =>
            "還沒有書籤。在文件頁面按工具列的書籤圖示（Ctrl+D）加入；\
             加入時會記下畫面頂端所在的章節，開啟時跳到那裡。",
        NoVisits => "還沒有閱讀紀錄。開啟的文件會依時間記在這裡（每份文件一筆，最多 500 份）。",
        Missing => "失效：找不到檔案（可能已被刪除，或在書庫外、用其他程式移動）",
        RemoveMissing { count: usize } => "移除失效的書籤（{count} 個）",
        RemoveBookmarkTip => "移除這個書籤",
        RemoveVisitTip => "刪除這筆紀錄",
        ClearVisits => "清除閱讀紀錄…",
        ClearQuestion => "確定要清除全部的閱讀紀錄嗎？",
        Clear => "清除",
    }

    pub(crate) enum Count {
        AllBookmarks { total: usize } => "共 {total} 個書籤",
        NoBookmarkFound { filter: String, total: usize } =>
            "沒有符合「{filter}」的項目（共 {total} 個書籤）",
        BookmarksFound { shown: usize, total: usize } =>
            "符合 {shown} 個書籤（共 {total} 個書籤）",
        AllVisits { total: usize } => "共 {total} 份文件",
        NoVisitFound { filter: String, total: usize } =>
            "沒有符合「{filter}」的項目（共 {total} 份文件）",
        VisitsFound { shown: usize, total: usize } => "符合 {shown} 份文件（共 {total} 份文件）",
    }

    pub(crate) enum Ago {
        Now => "剛剛",
        Minutes { count: u64 } => "{count} 分鐘前",
        Hours { count: u64 } => "{count} 小時前",
        Days { count: u64 } => "{count} 天前",
        Months { count: u64 } => "{count} 個月前",
        Years { count: u64 } => "{count} 年前",
    }

    pub(crate) enum Added {
        Now => "剛剛加入",
        Minutes { count: u64 } => "{count} 分鐘前加入",
        Hours { count: u64 } => "{count} 小時前加入",
        Days { count: u64 } => "{count} 天前加入",
        Months { count: u64 } => "{count} 個月前加入",
        Years { count: u64 } => "{count} 年前加入",
    }

    pub(crate) enum Notice {
        Added { name: String } => "已加入書籤：{name}",
        Removed { name: String } => "已移除書籤：{name}",
        CannotAdd => "這份文件沒有開啟，無法加入書籤",
        VisitsCleared => "已清除閱讀紀錄",
        BookmarksNotSaved { error: Phrase } => "無法寫入書籤：{error}",
        VisitsNotSaved { error: Phrase } => "無法寫入閱讀紀錄：{error}",
    }

    pub(crate) enum Problem {
        BookmarksCorrupt { path: String } =>
            "書籤檔已損毀，已改名為 {path} 保留，並從空白開始。",
        BookmarksUnreadable { error: Phrase } =>
            "書籤無法讀取，這次不會寫入書籤：{error}",
        VisitsCorrupt { path: String } =>
            "閱讀紀錄檔已損毀，已改名為 {path} 保留，並從空白開始。",
        VisitsUnreadable { error: Phrase } =>
            "閱讀紀錄無法讀取，這次不會寫入閱讀紀錄：{error}",
        Both { bookmarks: Phrase, visits: Phrase } => "{bookmarks}\n{visits}",
    }
}
