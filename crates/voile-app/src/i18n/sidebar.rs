use super::{Phrase, messages};

messages! {
    pub(crate) enum Tree {
        Title => { zh: "書庫", en: "Library", ja: "ライブラリ" },
        ToggleTip => {
            zh: "顯示或隱藏書庫檔案樹（Ctrl+B）",
            en: "Show or hide the library file tree (Ctrl+B)",
            ja: "ライブラリのファイルツリーの表示／非表示（Ctrl+B）",
        },
        Empty => {
            zh: "還沒有書庫。新增書庫後，這裡會列出其中的 Markdown 文件。",
            en: "There are no libraries yet. When you add one, its Markdown documents are \
                 listed here.",
            ja: "ライブラリはまだありません。追加すると、中の Markdown ドキュメントがここに表示\
                 されます。",
        },
        NoDocuments => {
            zh: "沒有 Markdown 文件",
            en: "No Markdown documents",
            ja: "Markdown ドキュメントがありません",
        },
        Opening => { zh: "讀取索引中…", en: "Reading the index…", ja: "インデックスを読み取り中…" },
        Scanning { done: usize, total: usize } => {
            zh: "掃描中 {done}／{total}",
            en: "Scanning {done}/{total}",
            ja: "スキャン中 {done}／{total}",
        },
        Listing => { zh: "整理清單中…", en: "Preparing the list…", ja: "一覧を準備中…" },
        CannotList { error: Phrase } => {
            zh: "無法列出文件：{error}",
            en: "Couldn't list the documents: {error}",
            ja: "ドキュメントの一覧を表示できませんでした：{error}",
        },
    }

    pub(crate) enum TreeMenuItem {
        Search => {
            zh: "在這個書庫搜尋…",
            en: "Search this library…",
            ja: "このライブラリを検索…",
        },
        Outline => { zh: "大綱", en: "Outline", ja: "アウトライン" },
        CollapseAll => { zh: "全部收合", en: "Collapse all", ja: "すべて折りたたむ" },
        Rescan => { zh: "重新掃描", en: "Rescan", ja: "再スキャン" },
        RemoveLibrary => { zh: "移除書庫…", en: "Remove library…", ja: "ライブラリの登録を解除…" },
        AddLibrary => { zh: "新增書庫…", en: "Add library…", ja: "ライブラリを追加…" },
        ManageLibraries => { zh: "管理書庫…", en: "Manage libraries…", ja: "ライブラリを管理…" },
        Rename => { zh: "重新命名…", en: "Rename…", ja: "名前の変更…" },
        Delete => { zh: "刪除…", en: "Delete…", ja: "削除…" },
        NewFile => { zh: "新增檔案…", en: "New file…", ja: "新しいファイル…" },
        NewFolder => { zh: "新增資料夾…", en: "New folder…", ja: "新しいフォルダー…" },
    }

    pub(crate) enum Notice {
        FolderCreated { path: String } => {
            zh: "已新增資料夾：{path}",
            en: "The folder was created: {path}",
            ja: "フォルダーを作成しました：{path}",
        },
        NotInTree => {
            zh: "檔案樹裡還沒有這份文件（書庫可能還在掃描，或不收錄這種檔案）",
            en: "This document isn't in the file tree yet. The library may still be scanning, \
                 or this type of file isn't included.",
            ja: "このドキュメントはまだファイルツリーにありません。ライブラリをスキャン中か、対\
                 象外の種類のファイルです。",
        },
    }
}
