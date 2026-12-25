use super::{Phrase, messages};

messages! {
    pub(crate) enum Create {
        Document => { zh: "新增檔案", en: "New file", ja: "新しいファイル" },
        DocumentName => { zh: "檔案名稱", en: "File name", ja: "ファイル名" },
        DocumentNote => {
            zh: "沒有輸入 .md 或 .markdown 時，會自動加上 .md。",
            en: "If the name doesn't end in .md or .markdown, .md is added automatically.",
            ja: "名前の末尾が .md か .markdown でないときは、.md を自動的に付けます。",
        },
        Folder => { zh: "新增資料夾", en: "New folder", ja: "新しいフォルダー" },
        FolderName => { zh: "資料夾名稱", en: "Folder name", ja: "フォルダー名" },
        FolderNote => {
            zh: "只建立資料夾，不會開啟任何文件。",
            en: "This only creates the folder. No document is opened.",
            ja: "フォルダーを作成するだけで、ドキュメントは開きません。",
        },
        Submit => { zh: "建立", en: "Create", ja: "作成" },
        SuggestedName => { zh: "未命名.md", en: "Untitled.md", ja: "無題.md" },
    }

    pub(crate) enum Notice {
        Created { path: String } => {
            zh: "已新增：{path}",
            en: "The file was created: {path}",
            ja: "ファイルを作成しました：{path}",
        },
        CreatedLocked { path: String } => {
            zh: "已新增：{path}。這個分頁已鎖定編輯，按 Ctrl+E 解除後才能輸入",
            en: "The file was created: {path}. Editing is locked in this tab, so press Ctrl+E \
                 to unlock it before typing.",
            ja: "ファイルを作成しました：{path}。このタブの編集はロックされています。Ctrl+E で解\
                 除すると入力できます。",
        },
        CreatedNotOpened { path: String } => {
            zh: "已新增：{path}，但沒有開啟",
            en: "The file was created but wasn't opened: {path}",
            ja: "ファイルを作成しましたが、開いていません：{path}",
        },
        CreatedNotOpenedBecause { path: String, reason: Phrase } => {
            zh: "已新增：{path}，但沒有開啟：{reason}",
            en: "The file was created: {path}. It wasn't opened: {reason}",
            ja: "ファイルを作成しました：{path}。開いていません：{reason}",
        },
        Failed { error: Phrase } => {
            zh: "沒有新增檔案：{error}",
            en: "Couldn't create the file: {error}",
            ja: "ファイルを作成できませんでした：{error}",
        },
    }
}
