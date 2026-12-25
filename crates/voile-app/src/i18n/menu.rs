use super::{Phrase, messages};

messages! {
    pub(crate) enum More {
        Tip => {
            zh: "更多動作與設定",
            en: "More actions and settings",
            ja: "その他の操作と設定",
        },
        Open => { zh: "開啟檔案…", en: "Open file…", ja: "ファイルを開く…" },
        Save => { zh: "儲存", en: "Save", ja: "保存" },
        Reload => { zh: "重新載入", en: "Reload", ja: "再読み込み" },
        Relocate => { zh: "改名／移動…", en: "Rename or move…", ja: "名前の変更／移動…" },
        Split => { zh: "左右對照", en: "Side by side", ja: "左右に並べて表示" },
        EndSplit => { zh: "結束左右對照", en: "Exit side by side", ja: "並べて表示を終了" },
        Library => { zh: "書庫", en: "Library", ja: "ライブラリ" },
        SearchResults => { zh: "搜尋結果", en: "Search results", ja: "検索結果" },
        Bookmarks => { zh: "書籤", en: "Bookmarks", ja: "ブックマーク" },
        Visits => { zh: "閱讀紀錄", en: "Reading history", ja: "閲覧履歴" },
        Settings => { zh: "設定", en: "Settings", ja: "設定" },
        About => { zh: "關於", en: "About", ja: "バージョン情報" },
    }

    pub(crate) enum TabMenuItem {
        Close => { zh: "關閉分頁", en: "Close tab", ja: "タブを閉じる" },
        CloseOthers => { zh: "關閉其他分頁", en: "Close other tabs", ja: "他のタブを閉じる" },
        CloseSaved => {
            zh: "關閉已儲存的分頁",
            en: "Close saved tabs",
            ja: "保存済みのタブを閉じる",
        },
        BesideRight => { zh: "在右邊對照", en: "Open on the right", ja: "右側に並べる" },
        BesideLeft => { zh: "在左邊對照", en: "Open on the left", ja: "左側に並べる" },
        Lock => { zh: "鎖定編輯", en: "Lock editing", ja: "編集をロック" },
        Unlock => { zh: "解除鎖定", en: "Unlock", ja: "ロックを解除" },
        AddBookmark => { zh: "加入書籤", en: "Add bookmark", ja: "ブックマークに追加" },
        RemoveBookmark => { zh: "移除書籤", en: "Remove bookmark", ja: "ブックマークから削除" },
        CopyLink => {
            zh: "複製成 Markdown 連結",
            en: "Copy as Markdown link",
            ja: "Markdown リンクとしてコピー",
        },
        ShowInExplorer => {
            zh: "在檔案總管中顯示",
            en: "Show in File Explorer",
            ja: "エクスプローラーで表示",
        },
        ShowInTree => {
            zh: "在檔案樹中顯示",
            en: "Show in file tree",
            ja: "ファイルツリーで表示",
        },
    }

    pub(crate) enum TabNotice {
        ExplorerFailed { error: Phrase } => {
            zh: "無法開啟檔案總管：{error}",
            en: "Couldn’t open File Explorer: {error}",
            ja: "エクスプローラーを開けませんでした：{error}",
        },
        LinkCopied { link: String } => {
            zh: "已複製連結：{link}",
            en: "The link was copied: {link}",
            ja: "リンクをコピーしました：{link}",
        },
        FileGone { path: String } => {
            zh: "檔案已不存在：{path}",
            en: "The file no longer exists: {path}",
            ja: "ファイルはもう存在しません：{path}",
        },
    }

    pub(crate) enum TextMenu {
        RepairLink => { zh: "修復連結…", en: "Repair link…", ja: "リンクを修復…" },
        Cut => { zh: "剪下", en: "Cut", ja: "切り取り" },
        Copy => { zh: "複製", en: "Copy", ja: "コピー" },
        Paste => { zh: "貼上", en: "Paste", ja: "貼り付け" },
        SelectAll => { zh: "全選", en: "Select all", ja: "すべて選択" },
        SearchSelection => {
            zh: "在書庫搜尋選取的文字",
            en: "Search library for selection",
            ja: "選択範囲をライブラリで検索",
        },
        Private => { zh: "防窺", en: "Mark as private", ja: "非公開にする" },
        NotPrivate => { zh: "取消防窺", en: "Remove private mark", ja: "非公開を解除" },
        Bold => { zh: "粗體", en: "Bold", ja: "太字" },
        NotBold => { zh: "取消粗體", en: "Remove bold", ja: "太字を解除" },
        Italic => { zh: "斜體", en: "Italic", ja: "斜体" },
        NotItalic => { zh: "取消斜體", en: "Remove italic", ja: "斜体を解除" },
    }

    pub(crate) enum TextNotice {
        CannotPrivate => {
            zh: "這段選取無法防窺：碰到程式碼區塊、或跨過表格儲存格等無法包起來的位置",
            en: "This selection can’t be marked as private: It touches a code block or crosses \
                 a boundary that can’t be enclosed, such as a table cell",
            ja: "選択範囲を非公開にできません：コードブロックに触れているか、表のセルなど、\
                 まとめて囲めない位置をまたいでいます",
        },
        PrivateHeading => {
            zh: "標題不能使用防窺",
            en: "Headings can’t be marked as private",
            ja: "見出しは非公開にできません",
        },
        CannotStyle => {
            zh: "這段選取無法套用格式：會和連結、程式碼或防窺交錯",
            en: "This selection can’t be formatted: It would overlap a link, code, or private text",
            ja: "選択範囲に書式を設定できません：リンク、コード、または非公開テキストと交差します",
        },
    }
}
