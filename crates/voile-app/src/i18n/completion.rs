use super::{Phrase, counted, messages};

messages! {
    pub(crate) enum Listing {
        Loading => { zh: "讀取中…", en: "Loading…", ja: "読み込み中…" },
        NoFiles => {
            zh: "沒有符合的資料夾或 Markdown 檔",
            en: "No matching folders or Markdown files",
            ja: "一致するフォルダーや Markdown ファイルはありません",
        },
        NoSections => {
            zh: "沒有符合的章節",
            en: "No matching sections",
            ja: "一致するセクションはありません",
        },
    }

    pub(crate) enum Fault {
        NoDocument => {
            zh: "目前沒有開啟的文件，「#」前面要先寫檔案路徑",
            en: "No document is open. Enter a file path before the \"#\".",
            ja: "開いているドキュメントがありません。「#」の前にファイルのパスを入力してください。",
        },
        BackgroundFailed { error: Phrase } => {
            zh: "無法啟動背景工作：{error}",
            en: "Couldn't start a background task: {error}",
            ja: "バックグラウンド処理を開始できませんでした：{error}",
        },
        TimedOut { seconds: u64 } => {
            zh: "讀取超過 {seconds} 秒沒有回應，再按一次 Tab 重試",
            en: "There was no response after {waited}. Press Tab to try again."
                with (waited = counted(seconds, "second", "seconds")),
            ja: "{seconds} 秒以上応答がありません。もう一度 Tab を押すと再試行します。",
        },
        Interrupted => {
            zh: "讀取時發生錯誤",
            en: "An error occurred while loading",
            ja: "読み込み中にエラーが発生しました",
        },
        FolderMissing { path: String } => {
            zh: "找不到這個資料夾：{path}",
            en: "Couldn't find this folder: {path}",
            ja: "フォルダーが見つかりません：{path}",
        },
        FolderDenied { path: String } => {
            zh: "沒有權限讀取這個資料夾：{path}",
            en: "You don't have permission to read this folder: {path}",
            ja: "このフォルダーを読み取る権限がありません：{path}",
        },
        FolderUnreadable { path: String, error: Phrase } => {
            zh: "讀不到這個資料夾：{path}（{error}）",
            en: "Couldn't read this folder: {path} ({error})",
            ja: "このフォルダーを読み取れませんでした：{path}（{error}）",
        },
        DocumentMissing { path: String } => {
            zh: "找不到這份文件：{path}",
            en: "Couldn't find this document: {path}",
            ja: "ドキュメントが見つかりません：{path}",
        },
    }
}
