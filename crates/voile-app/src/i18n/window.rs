use super::{Phrase, messages};

messages! {
    pub(crate) enum Bar {
        NewTab => { zh: "新分頁", en: "New tab", ja: "新しいタブ" },
        NewTabTip => {
            zh: "新分頁（Ctrl+T）",
            en: "New tab (Ctrl+T)",
            ja: "新しいタブ（Ctrl+T）",
        },
        CloseTab => { zh: "關閉分頁", en: "Close tab", ja: "タブを閉じる" },
        CloseDialog => { zh: "關閉（Esc）", en: "Close (Esc)", ja: "閉じる（Esc）" },
        Address => {
            zh: "輸入檔案路徑或搜尋書庫，按 Enter",
            en: "Enter a file path or search the library, then press Enter",
            ja: "ファイルのパスか検索する語句を入力して Enter",
        },
        Back => { zh: "上一頁（Alt+←）", en: "Back (Alt+←)", ja: "戻る（Alt+←）" },
        Forward => { zh: "下一頁（Alt+→）", en: "Forward (Alt+→)", ja: "進む（Alt+→）" },
        ZoomTip => {
            zh: "閱讀區的字級（Ctrl+＝ 放大、Ctrl+－ 縮小）；按一下回到 100%",
            en: "Text size in the reading area (Ctrl+= to increase, Ctrl+- to decrease). \
                 Click to reset to 100%.",
            ja: "閲覧エリアの文字サイズ（Ctrl+= で拡大、Ctrl+- で縮小）。クリックすると \
                 100% に戻ります。",
        },
    }

    pub(crate) enum Welcome {
        Help => {
            zh: "按「開啟檔案…」（Ctrl+O）、把 .md 檔拖進視窗，或在上方網址列輸入路徑。",
            en: "Press \"Open file…\" (Ctrl+O), drag a .md file into the window, or enter a path \
                 in the address bar above.",
            ja: "「ファイルを開く…」（Ctrl+O）を押すか、.md ファイルをウィンドウにドラッグするか、\
                 上のアドレスバーにパスを入力してください。",
        },
        Open => { zh: "開啟檔案…", en: "Open file…", ja: "ファイルを開く…" },
        Create => { zh: "新增檔案…", en: "New file…", ja: "新しいファイル…" },
        CreateTip => {
            zh: "選位置與檔名，建立空白的 Markdown 檔案並開始編輯（Ctrl+N）",
            en: "Choose a location and name, create a blank Markdown file, and start editing \
                 (Ctrl+N)",
            ja: "場所と名前を選び、空の Markdown ファイルを作成して編集を始めます（Ctrl+N）",
        },
        About { app: &'static str } => {
            zh: "關於 {app}（F1）",
            en: "About {app} (F1)",
            ja: "{app} について（F1）",
        },
        Drafts => { zh: "未存的草稿", en: "Unsaved drafts", ja: "未保存の下書き" },
        DraftsNote => {
            zh: "這些檔案有上次未存的變更，點一下開啟並還原。",
            en: "These files have unsaved changes from last time. Click one to open it and \
                 restore them.",
            ja: "前回保存しなかった変更があるファイルです。クリックすると、開いて変更を復元します。",
        },
    }

    pub(crate) enum Reading {
        Loading => { zh: "載入中…", en: "Loading…", ja: "読み込み中…" },
    }

    pub(crate) enum Problem {
        Missing => {
            zh: "找不到這份文件",
            en: "Couldn't find this document",
            ja: "ドキュメントが見つかりません",
        },
        MissingDetail => {
            zh: "檔案不存在，可能已被移動、改名或刪除。",
            en: "The file doesn't exist. It may have been moved, renamed, or deleted.",
            ja: "ファイルが存在しません。移動、名前の変更、または削除された可能性があります。",
        },
        MissingWithDraft => {
            zh: "檔案不存在，可能已被移動、改名或刪除。\n\n\
                 這份文件有未存的草稿（上次未存的變更），沒有遺失。\
                 檔案回到原路徑時會自動載入並還原草稿；\
                 若檔案已刪除，可在原路徑建立同名的空白檔案，再選「使用我的草稿」。",
            en: "The file doesn't exist. It may have been moved, renamed, or deleted.\n\n\
                 This document has an unsaved draft with your changes from last time. Nothing \
                 was lost. When the file is back at its original path, it will load \
                 automatically and the draft will be restored. If the file was deleted, create \
                 a blank file with the same name at the original path, then choose \"Use my draft\".",
            ja: "ファイルが存在しません。移動、名前の変更、または削除された可能性があります。\n\n\
                 このドキュメントには未保存の下書き（前回保存しなかった変更）があり、\
                 失われていません。ファイルが元のパスに戻ると、自動的に読み込んで下書きを\
                 復元します。ファイルを削除した場合は、元のパスに同じ名前の空のファイルを作成し、\
                 「自分の下書きを使う」を選んでください。",
        },
        CannotOpen => {
            zh: "無法開啟這份文件",
            en: "Couldn't open this document",
            ja: "ドキュメントを開けませんでした",
        },
        Folder => {
            zh: "這是資料夾，不是 Markdown 檔案",
            en: "This is a folder, not a Markdown file",
            ja: "Markdown ファイルではなく、フォルダーです",
        },
        NotMarkdown => {
            zh: "連結指向的不是 Markdown 檔案（副檔名須為 .md、.markdown 等）。\
                 要以 Markdown 顯示，請用「開啟檔案」或拖進視窗。",
            en: "The link doesn't point to a Markdown file (with an extension such as .md or \
                 .markdown). To view the file as Markdown, use \"Open file\" or drag it into the \
                 window.",
            ja: "リンク先は Markdown ファイルではありません（拡張子が .md、.markdown などのファイル\
                 だけを開きます）。Markdown として表示するには、「ファイルを開く」を使うか、\
                 ウィンドウにドラッグしてください。",
        },
        NotText => {
            zh: "內容不是 UTF-8 文字，可能是圖片、執行檔等二進位檔案，或使用其他編碼（例如 Big5）。",
            en: "The content isn't UTF-8 text. It may be a binary file, such as an image or a \
                 program, or use another encoding, such as Big5.",
            ja: "内容が UTF-8 のテキストではありません。画像や実行ファイルなどのバイナリファイルか、\
                 ほかの文字コード（Shift_JIS など）を使っている可能性があります。",
        },
        GoBack => { zh: "回上一頁", en: "Go back", ja: "前のページに戻る" },
        Reload => { zh: "重新載入", en: "Reload", ja: "再読み込み" },
    }

    pub(crate) enum FilePicker {
        Title => {
            zh: "開啟檔案（一律以 Markdown 顯示）",
            en: "Open file (always shown as Markdown)",
            ja: "ファイルを開く（常に Markdown として表示）",
        },
        Text => { zh: "文字檔", en: "Text files", ja: "テキストファイル" },
        All => { zh: "所有檔案", en: "All files", ja: "すべてのファイル" },
    }

    pub(crate) enum Notice {
        FontFallback => {
            zh: "內建字型無法載入，改用微軟正黑體與 Consolas",
            en: "Couldn't load the built-in fonts, so Microsoft JhengHei and Consolas are in use",
            ja: "内蔵フォントを読み込めないため、Yu Gothic UI と Consolas を使います",
        },
        SessionUnreadable { error: Phrase } => {
            zh: "上次的瀏覽狀態無法讀取，以空白狀態開啟。{error}",
            en: "Couldn't read your last session, so the app started empty: {error}",
            ja: "前回の閲覧状態を読み取れないため、空の状態で開きました：{error}",
        },
        UnsupportedLink { url: String } => {
            zh: "不支援這種連結，未開啟：{url}",
            en: "This kind of link isn't supported, so it wasn't opened: {url}",
            ja: "この種類のリンクには対応していないため、開きませんでした：{url}",
        },
        OpenedInNewTab { path: String } => {
            zh: "已在新分頁開啟：{path}",
            en: "Opened in a new tab: {path}",
            ja: "新しいタブで開きました：{path}",
        },
        NoHeading { anchor: String } => {
            zh: "這份文件裡找不到標題「#{anchor}」",
            en: "This document has no heading \"#{anchor}\"",
            ja: "このドキュメントに見出し「#{anchor}」はありません",
        },
        OpeningExternal { url: String } => {
            zh: "以系統預設程式開啟：{url}",
            en: "Opening in the default app: {url}",
            ja: "既定のアプリで開きます：{url}",
        },
        ExternalFailed { url: String, error: Phrase } => {
            zh: "無法開啟外部連結 {url}：{error}",
            en: "Couldn't open the external link {url}: {error}",
            ja: "外部リンク {url} を開けませんでした：{error}",
        },
    }

    pub(crate) enum Handover {
        Failed { error: Phrase } => {
            zh: "無法把檔案交給已開啟的視窗。{error}",
            en: "Couldn't open the file in the window that's already open: {error}",
            ja: "すでに開いているウィンドウでファイルを開けませんでした：{error}",
        },
        NoAnswer { app: &'static str } => {
            zh: "{app}已經開著，但沒有回應，所以沒有開啟檔案。請稍後再試，或先關閉已開啟的視窗。",
            en: "{app} is already open but didn't respond, so the file wasn't opened. Try again \
                 later, or close the open window first.",
            ja: "{app} はすでに開いていますが、応答がないためファイルを開きませんでした。\
                 しばらくしてからもう一度試すか、開いているウィンドウを閉じてください。",
        },
    }
}
