use super::{List, Phrase, counted, messages};

messages! {
    pub(crate) enum Rename {
        Document => {
            zh: "重新命名文件",
            en: "Rename document",
            ja: "ドキュメントの名前を変更",
        },
        DocumentName => { zh: "檔案名稱", en: "File name", ja: "ファイル名" },
        DocumentNote => {
            zh: "連到它的連結會一起更新。沒有輸入 .md 或 .markdown 時，會自動加上 .md。",
            en: "Links to it are updated too. If the name doesn't end in .md or .markdown, .md \
                 is added automatically.",
            ja: "このドキュメントへのリンクも更新されます。名前の末尾が .md か .markdown でない\
                 ときは、.md を自動的に付けます。",
        },
        Folder => { zh: "重新命名資料夾", en: "Rename folder", ja: "フォルダーの名前を変更" },
        FolderName => { zh: "資料夾名稱", en: "Folder name", ja: "フォルダー名" },
        FolderNote => {
            zh: "裡面的檔案跟著資料夾走，指到裡面的連結與圖片會一起更新。",
            en: "The files inside stay with the folder, and links and images that point to them \
                 are updated too.",
            ja: "中のファイルはフォルダーと一緒に移動し、中を指すリンクと画像も更新されます。",
        },
        Planning => {
            zh: "正在找出要更新的連結…",
            en: "Finding links to update…",
            ja: "更新するリンクを確認中…",
        },
        Running => { zh: "正在改名…", en: "Renaming…", ja: "名前を変更中…" },
        Submit => { zh: "重新命名", en: "Rename", ja: "名前の変更" },
        Confirm => {
            zh: "重新命名並更新連結",
            en: "Rename and update links",
            ja: "名前を変更してリンクを更新",
        },
        Effect { documents: usize, links: usize } => {
            zh: "會更新 {documents} 份文件中的 {links} 個連結。",
            en: "This will update {changed} in {places}." with (
                changed = counted(links, "link", "links"),
                places = counted(documents, "document", "documents"),
            ),
            ja: "{documents} 件のドキュメントにある {links} 件のリンクを更新します。",
        },
        Unreadable { count: usize, names: List<String> } => {
            zh: "有 {count} 份文件無法讀取，裡面的連結不會更新：{names}",
            en: if one(count) "1 document couldn't be read, so its links won't be updated: {names}"
                else "{count} documents couldn't be read, so their links won't be updated: {names}",
            ja: "{count} 件のドキュメントを読み取れないため、中のリンクは更新されません：{names}",
        },
    }

    pub(crate) enum Problem {
        SameName => {
            zh: "和目前的名稱相同，沒有改名",
            en: "This is already the current name, so nothing was renamed",
            ja: "現在の名前と同じため、変更していません",
        },
        NoLibraries => {
            zh: "無法讀取書庫清單",
            en: "Couldn't read the library list",
            ja: "ライブラリの一覧を読み取れませんでした",
        },
        Failed { error: Phrase } => {
            zh: "沒有改名：{error}",
            en: "Couldn't rename: {error}",
            ja: "名前を変更できませんでした：{error}",
        },
    }
}
