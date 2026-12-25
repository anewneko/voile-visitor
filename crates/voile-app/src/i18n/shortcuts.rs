use super::messages;

messages! {
    pub(crate) enum List {
        Note => {
            zh: "只列出按鍵，不能修改。",
            en: "These are the available shortcuts. They can't be changed.",
            ja: "キーの一覧です。変更はできません。",
        },
        Or => { zh: "／", en: "/", ja: "／" },
    }

    pub(crate) enum Group {
        Files => { zh: "檔案與分頁", en: "Files and tabs", ja: "ファイルとタブ" },
        Browsing => { zh: "瀏覽與搜尋", en: "Browsing and search", ja: "閲覧と検索" },
        Editing => { zh: "編輯", en: "Editing", ja: "編集" },
        InEditor => { zh: "編輯框內", en: "In the editor", ja: "編集ボックス内" },
        Libraries => {
            zh: "書庫與檔案樹",
            en: "Libraries and file tree",
            ja: "ライブラリとファイルツリー",
        },
        Menus => { zh: "選單與介面", en: "Menus and interface", ja: "メニューと画面" },
    }

    pub(crate) enum Action {
        Open => { zh: "開啟檔案", en: "Open file", ja: "ファイルを開く" },
        Create => { zh: "新增檔案", en: "New file", ja: "新しいファイル" },
        Save => { zh: "儲存", en: "Save", ja: "保存" },
        NewTab => { zh: "新分頁", en: "New tab", ja: "新しいタブ" },
        CloseTab => { zh: "關閉分頁", en: "Close tab", ja: "タブを閉じる" },
        CycleTab => {
            zh: "切換到下一個／上一個分頁",
            en: "Next / previous tab",
            ja: "次／前のタブに切り替え",
        },
        Split => {
            zh: "開始／結束左右對照",
            en: "Start or exit side by side",
            ja: "左右に並べて表示／終了",
        },
        SwitchHalf => {
            zh: "對照時換邊",
            en: "Switch sides in side by side",
            ja: "並べて表示中に左右を移動",
        },
        OpenInBackground => {
            zh: "在背景分頁開連結",
            en: "Open link in background tab",
            ja: "リンクをバックグラウンドのタブで開く",
        },
        History => { zh: "上一頁／下一頁", en: "Back / forward", ja: "戻る／進む" },
        Reload => { zh: "重新載入", en: "Reload", ja: "再読み込み" },
        Address => { zh: "網址列", en: "Address bar", ja: "アドレスバー" },
        Complete => {
            zh: "補完路徑或章節",
            en: "Complete path or section",
            ja: "パスまたはセクションを補完",
        },
        Find => { zh: "頁內搜尋", en: "Find in page", ja: "ページ内検索" },
        FindNext => { zh: "下一處／上一處", en: "Next / previous match", ja: "次へ／前へ" },
        SelectPage => { zh: "全選整頁", en: "Select whole page", ja: "ページ全体を選択" },
        CopySelection => {
            zh: "複製選取的文字",
            en: "Copy selected text",
            ja: "選択したテキストをコピー",
        },
        ToggleBookmark => {
            zh: "加入／移除書籤",
            en: "Add or remove bookmark",
            ja: "ブックマークに追加／削除",
        },
        Bookmarks => { zh: "書籤", en: "Bookmarks", ja: "ブックマーク" },
        Visits => { zh: "閱讀紀錄", en: "Reading history", ja: "閲覧履歴" },
        Zoom => {
            zh: "字級放大／縮小／回到 100%",
            en: "Increase / decrease / reset text size",
            ja: "文字サイズを拡大／縮小／100% に戻す",
        },
        ZoomWithWheel => {
            zh: "用滾輪縮放字級",
            en: "Change text size with the wheel",
            ja: "ホイールで文字サイズを変更",
        },
        ToggleLock => {
            zh: "編輯與鎖定切換",
            en: "Switch between Edit and Locked",
            ja: "編集とロックを切り替え",
        },
        LeaveEditor => { zh: "離開編輯", en: "Stop editing", ja: "編集を終了" },
        Undo => { zh: "復原／重做", en: "Undo / redo", ja: "元に戻す／やり直し" },
        TogglePrivate => {
            zh: "防窺／取消防窺",
            en: "Mark as private or remove mark",
            ja: "非公開にする／解除",
        },
        MoveBlocks => {
            zh: "搬移選取的段落",
            en: "Move selected blocks",
            ja: "選択したブロックを移動",
        },
        Emphasis => { zh: "粗體／斜體", en: "Bold / italic", ja: "太字／斜体" },
        Indent => {
            zh: "縮排／取消縮排",
            en: "Indent / outdent",
            ja: "インデント／インデント解除",
        },
        MoveByWord => { zh: "以字為單位移動", en: "Move by word", ja: "単語単位で移動" },
        DeleteWord => {
            zh: "刪除前／後一個字",
            en: "Delete previous / next word",
            ja: "前／次の単語を削除",
        },
        Ends => { zh: "到開頭／結尾", en: "Go to start / end", ja: "先頭／末尾へ移動" },
        SelectAll => { zh: "全選", en: "Select all", ja: "すべて選択" },
        Clipboard => {
            zh: "剪下／複製／貼上",
            en: "Cut / copy / paste",
            ja: "切り取り／コピー／貼り付け",
        },
        Library => { zh: "書庫", en: "Library", ja: "ライブラリ" },
        ToggleTree => {
            zh: "顯示／隱藏檔案樹",
            en: "Show or hide file tree",
            ja: "ファイルツリーの表示／非表示",
        },
        Relocate => {
            zh: "改名／移動文件",
            en: "Rename or move document",
            ja: "ドキュメントの名前の変更／移動",
        },
        RenameItem => {
            zh: "重新命名檔案樹的項目",
            en: "Rename item in file tree",
            ja: "ファイルツリーの項目の名前を変更",
        },
        DeleteItem => {
            zh: "刪除檔案樹的項目",
            en: "Delete item in file tree",
            ja: "ファイルツリーの項目を削除",
        },
        MoreMenu => { zh: "「⋯」選單", en: "\"⋯\" menu", ja: "「⋯」メニュー" },
        ContextMenu => { zh: "右鍵選單", en: "Right-click menu", ja: "右クリックメニュー" },
        ChooseInMenu => { zh: "在選單裡選擇", en: "Choose in a menu", ja: "メニューの項目を選択" },
        CloseOverlay => {
            zh: "關閉彈窗或選單",
            en: "Close dialog or menu",
            ja: "ダイアログやメニューを閉じる",
        },
        Settings => { zh: "設定", en: "Settings", ja: "設定" },
        About => { zh: "關於", en: "About", ja: "バージョン情報" },
    }

    pub(crate) enum Key {
        Plain { keys: &'static str } => { zh: "{keys}", en: "{keys}", ja: "{keys}" },
        ClickLink => { zh: "Ctrl＋點連結", en: "Ctrl+click", ja: "Ctrl+クリック" },
        Wheel => { zh: "Ctrl＋滾輪", en: "Ctrl+wheel", ja: "Ctrl+ホイール" },
        BrowserBack => { zh: "瀏覽器上一頁鍵", en: "Browser Back key", ja: "ブラウザーの戻るキー" },
        BrowserForward => {
            zh: "瀏覽器下一頁鍵",
            en: "Browser Forward key",
            ja: "ブラウザーの進むキー",
        },
        ZoomIn => { zh: "Ctrl+＝", en: "Ctrl+=", ja: "Ctrl+=" },
        ZoomInPlus => { zh: "Ctrl+＋", en: "Ctrl++", ja: "Ctrl++" },
        ZoomOut => { zh: "Ctrl+－", en: "Ctrl+-", ja: "Ctrl+-" },
        Menu => { zh: "選單鍵", en: "Menu key", ja: "メニューキー" },
        Space => { zh: "空白鍵", en: "Space", ja: "Space キー" },
    }
}
