use super::{Phrase, untranslated};

untranslated! {
    pub(crate) enum Delete {
        Document => "刪除文件",
        DocumentQuestion { name: String } => "要刪除文件「{name}」嗎？",
        Folder => "刪除資料夾",
        FolderQuestion { name: String } => "要刪除資料夾「{name}」嗎？",
        Note => "會移到資源回收筒，需要時可以從那裡還原。",
        Planning => "正在查詢內容與連到它的文件…",
        Running => "正在刪除…",
        Submit => "移到資源回收筒",
    }

    pub(crate) enum Inside {
        Nothing => "裡面沒有檔案。",
        Documents { documents: usize } => "裡面有 {documents} 份文件。",
        Files { documents: usize, others: usize } =>
            "裡面有 {documents} 份文件、{others} 個其他檔案。",
        NothingSoFar => "裡面沒有檔案。有些資料夾讀不到，實際可能更多。",
        DocumentsSoFar { documents: usize } =>
            "裡面有 {documents} 份文件。有些資料夾讀不到，實際可能更多。",
        FilesSoFar { documents: usize, others: usize } =>
            "裡面有 {documents} 份文件、{others} 個其他檔案。有些資料夾讀不到，實際可能更多。",
    }

    pub(crate) enum Referrers {
        ToDocument { count: usize } => "{count} 份文件連到它，刪除後會變成斷鏈。",
        IntoFolder { count: usize } => "資料夾外有 {count} 份文件連到裡面，刪除後會變成斷鏈。",
        Unknown { error: Phrase } => "無法查詢有哪些文件連到它：{error}",
    }

    pub(crate) enum Notice {
        CannotDelete { error: Phrase } => "無法刪除：{error}",
        NotDeleted { error: Phrase } => "沒有刪除：{error}",
        Deleted { path: String } => "已移到資源回收筒：{path}",
        DeletedIndexLater { path: String, error: Phrase } =>
            "已移到資源回收筒：{path}；書庫索引稍後才會更新（{error}）",
    }
}
