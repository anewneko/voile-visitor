use super::{Phrase, counted, messages};

messages! {
    pub(crate) enum Delete {
        Document => { zh: "刪除文件", en: "Delete document", ja: "ドキュメントを削除" },
        DocumentQuestion { name: String } => {
            zh: "要刪除文件「{name}」嗎？",
            en: "Delete the document \"{name}\"?",
            ja: "ドキュメント「{name}」を削除しますか？",
        },
        Folder => { zh: "刪除資料夾", en: "Delete folder", ja: "フォルダーを削除" },
        FolderQuestion { name: String } => {
            zh: "要刪除資料夾「{name}」嗎？",
            en: "Delete the folder \"{name}\"?",
            ja: "フォルダー「{name}」を削除しますか？",
        },
        Note => {
            zh: "會移到資源回收筒，需要時可以從那裡還原。",
            en: "It will be moved to the Recycle Bin, where you can restore it if you need to.",
            ja: "ごみ箱に移動します。必要なときは、ごみ箱から復元できます。",
        },
        Planning => {
            zh: "正在查詢內容與連到它的文件…",
            en: "Checking the contents and the documents that link to it…",
            ja: "内容と、リンクしているドキュメントを確認中…",
        },
        Running => { zh: "正在刪除…", en: "Deleting…", ja: "削除中…" },
        Submit => { zh: "移到資源回收筒", en: "Move to Recycle Bin", ja: "ごみ箱に移動" },
    }

    pub(crate) enum Inside {
        Nothing => {
            zh: "裡面沒有檔案。",
            en: "The folder contains no files.",
            ja: "中にファイルはありません。",
        },
        Documents { documents: usize } => {
            zh: "裡面有 {documents} 份文件。",
            en: "The folder contains {found}."
                with (found = counted(documents, "document", "documents")),
            ja: "中にドキュメントが {documents} 件あります。",
        },
        Files { documents: usize, others: usize } => {
            zh: "裡面有 {documents} 份文件、{others} 個其他檔案。",
            en: "The folder contains {found} and {rest}." with (
                found = counted(documents, "document", "documents"),
                rest = counted(others, "other file", "other files"),
            ),
            ja: "中にドキュメントが {documents} 件、その他のファイルが {others} 件あります。",
        },
        NothingSoFar => {
            zh: "裡面沒有檔案。有些資料夾讀不到，實際可能更多。",
            en: "No files were found in the folder. Some folders couldn't be read, so there may \
                 be more.",
            ja: "中にファイルはありません。読み取れないフォルダーがあるため、実際はもっと多い可\
                 能性があります。",
        },
        DocumentsSoFar { documents: usize } => {
            zh: "裡面有 {documents} 份文件。有些資料夾讀不到，實際可能更多。",
            en: "The folder contains {found}. Some folders couldn't be read, so there may be \
                 more." with (found = counted(documents, "document", "documents")),
            ja: "中にドキュメントが {documents} 件あります。読み取れないフォルダーがあるため、実\
                 際はもっと多い可能性があります。",
        },
        FilesSoFar { documents: usize, others: usize } => {
            zh: "裡面有 {documents} 份文件、{others} 個其他檔案。有些資料夾讀不到，實際可能更多。",
            en: "The folder contains {found} and {rest}. Some folders couldn't be read, so \
                 there may be more." with (
                found = counted(documents, "document", "documents"),
                rest = counted(others, "other file", "other files"),
            ),
            ja: "中にドキュメントが {documents} 件、その他のファイルが {others} 件あります。読み\
                 取れないフォルダーがあるため、実際はもっと多い可能性があります。",
        },
    }

    pub(crate) enum Referrers {
        ToDocument { count: usize } => {
            zh: "{count} 份文件連到它，刪除後會變成斷鏈。",
            en: "Deleting it will leave broken links in {documents}."
                with (documents = counted(count, "document", "documents")),
            ja: "{count} 件のドキュメントがリンクしています。削除するとリンク切れになります。",
        },
        IntoFolder { count: usize } => {
            zh: "資料夾外有 {count} 份文件連到裡面，刪除後會變成斷鏈。",
            en: "Deleting it will leave broken links in {documents} outside the folder."
                with (documents = counted(count, "document", "documents")),
            ja: "フォルダーの外にある {count} 件のドキュメントが、中のファイルにリンクしています。\
                 削除するとリンク切れになります。",
        },
        Unknown { error: Phrase } => {
            zh: "無法查詢有哪些文件連到它：{error}",
            en: "Couldn't check which documents link to it: {error}",
            ja: "リンクしているドキュメントを確認できませんでした：{error}",
        },
    }

    pub(crate) enum Notice {
        CannotDelete { error: Phrase } => {
            zh: "無法刪除：{error}",
            en: "Can't delete: {error}",
            ja: "削除できません：{error}",
        },
        NotDeleted { error: Phrase } => {
            zh: "沒有刪除：{error}",
            en: "Couldn't delete: {error}",
            ja: "削除できませんでした：{error}",
        },
        Deleted { path: String } => {
            zh: "已移到資源回收筒：{path}",
            en: "Moved to the Recycle Bin: {path}",
            ja: "ごみ箱に移動しました：{path}",
        },
        DeletedIndexLater { path: String, error: Phrase } => {
            zh: "已移到資源回收筒：{path}；書庫索引稍後才會更新（{error}）",
            en: "Moved to the Recycle Bin: {path}; the library index will be updated later: \
                 {error}",
            ja: "ごみ箱に移動しました：{path}；ライブラリのインデックスは後で更新されます：\
                 {error}",
        },
    }
}
