use super::messages;

messages! {
    pub(crate) enum List {
        Note => "只列出按鍵，不能修改。",
        Or => "／",
    }

    pub(crate) enum Group {
        Files => "檔案與分頁",
        Browsing => "瀏覽與搜尋",
        Editing => "編輯",
        InEditor => "編輯框內",
        Libraries => "書庫與檔案樹",
        Menus => "選單與介面",
    }

    pub(crate) enum Action {
        Open => "開啟檔案",
        Create => "新增檔案",
        Save => "儲存",
        NewTab => "新分頁",
        CloseTab => "關閉分頁",
        CycleTab => "切換到下一個／上一個分頁",
        Split => "開始／結束左右對照",
        SwitchHalf => "對照時換邊",
        OpenInBackground => "在背景分頁開連結",
        History => "上一頁／下一頁",
        Reload => "重新載入",
        Address => "網址列",
        Complete => "補完路徑或章節",
        Find => "頁內搜尋",
        FindNext => "下一處／上一處",
        SelectPage => "全選整頁",
        CopySelection => "複製選取的文字",
        ToggleBookmark => "加入／移除書籤",
        Bookmarks => "書籤",
        Visits => "閱讀紀錄",
        Zoom => "字級放大／縮小／回到 100%",
        ZoomWithWheel => "用滾輪縮放字級",
        ToggleLock => "編輯與鎖定切換",
        LeaveEditor => "離開編輯",
        Undo => "復原／重做",
        TogglePrivate => "防窺／取消防窺",
        MoveBlocks => "搬移選取的段落",
        Emphasis => "粗體／斜體",
        Indent => "縮排／取消縮排",
        MoveByWord => "以字為單位移動",
        DeleteWord => "刪除前／後一個字",
        Ends => "到開頭／結尾",
        SelectAll => "全選",
        Clipboard => "剪下／複製／貼上",
        Library => "書庫",
        ToggleTree => "顯示／隱藏檔案樹",
        Relocate => "改名／移動文件",
        RenameItem => "重新命名檔案樹的項目",
        DeleteItem => "刪除檔案樹的項目",
        MoreMenu => "「⋯」選單",
        ContextMenu => "右鍵選單",
        ChooseInMenu => "在選單裡選擇",
        CloseOverlay => "關閉彈窗或選單",
        Settings => "設定",
        About => "關於",
    }

    pub(crate) enum Key {
        Plain { keys: &'static str } => "{keys}",
        ClickLink => "Ctrl＋點連結",
        Wheel => "Ctrl＋滾輪",
        BrowserBack => "瀏覽器上一頁鍵",
        BrowserForward => "瀏覽器下一頁鍵",
        ZoomIn => "Ctrl+＝",
        ZoomInPlus => "Ctrl+＋",
        ZoomOut => "Ctrl+－",
        Menu => "選單鍵",
        Space => "空白鍵",
    }
}
