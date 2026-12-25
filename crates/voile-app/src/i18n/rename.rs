use super::{List, Phrase, untranslated};

untranslated! {
    pub(crate) enum Rename {
        Document => "重新命名文件",
        DocumentName => "檔案名稱",
        DocumentNote => "連到它的連結會一起更新。沒有輸入 .md 或 .markdown 時，會自動加上 .md。",
        Folder => "重新命名資料夾",
        FolderName => "資料夾名稱",
        FolderNote => "裡面的檔案跟著資料夾走，指到裡面的連結與圖片會一起更新。",
        Planning => "正在找出要更新的連結…",
        Running => "正在改名…",
        Submit => "重新命名",
        Confirm => "重新命名並更新連結",
        Effect { documents: usize, links: usize } =>
            "會更新 {documents} 份文件中的 {links} 個連結。",
        Unreadable { count: usize, names: List<String> } =>
            "有 {count} 份文件無法讀取，裡面的連結不會更新：{names}",
    }

    pub(crate) enum Problem {
        SameName => "和目前的名稱相同，沒有改名",
        NoLibraries => "無法讀取書庫清單",
        Failed { error: Phrase } => "沒有改名：{error}",
    }
}
