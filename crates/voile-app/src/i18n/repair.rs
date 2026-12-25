use super::{Phrase, untranslated};

untranslated! {
    pub(crate) enum Repair {
        Title => "修復連結",
        FileLost { name: String } => "找不到檔案「{name}」",
        HeadingLost { name: String, heading: String } => "在「{name}」裡找不到標題「{heading}」",
        Note { links: usize } =>
            "書庫裡有 {links} 個連結連到這裡，會一起修復。寫入前會先列出來讓你確認。",
        PickDocument => "改連到哪一份文件？",
        PickHeading => "改連到哪一個標題？",
        NoDocuments => "書庫裡沒有檔名相同或相近的文件。要改連到別的檔案，請直接編輯連結。",
        NoHeadings => "這份文件裡沒有相近的標題。要改連到別的標題，請直接編輯連結。",
        Omitted { count: usize } => "另外還有 {count} 個比較不像的沒有列出。",
        SameName => "檔名相同",
        Create => "建立缺少的文件…",
        CreateNote => "在連結指向的位置建立空白文件，連結不用改。",
        CannotCreate { error: Phrase } => "不能建立：{error}",
        Back => "返回",
        Submit { links: usize } => "修復 {links} 個連結",
        CreateAndOpen => "建立並開啟",
        Finish => "完成",
    }

    pub(crate) enum Busy {
        Listing => "正在找相近的檔案或標題…",
        Planning => "正在找出要更新的連結…",
        Repairing => "正在更新連結…",
        Creating => "正在建立…",
    }

    pub(crate) enum Confirm {
        Replacement { name: String } => "改連到「{name}」",
        Effect { documents: usize, links: usize } =>
            "會更新 {documents} 份文件中的 {links} 個連結，只改連結目標，連結文字不變：",
        Nothing => "沒有可以更新的文件。",
        Links { count: usize } => "{count} 個連結",
        HeadingsLost { count: usize } =>
            "新文件裡沒有其中 {count} 個連結指定的標題，修復後還會列在「找不到標題」，可以再修一次。",
        LeftOut => "不會更新的部分",
        NoUndo => "會直接寫入檔案，無法用 Ctrl+Z 復原。",
    }

    pub(crate) enum Creation {
        Document => "會建立這份空白文件：",
        Folders => "這些資料夾還不存在，會一起建立：",
        HeadingsLost { count: usize } =>
            "有 {count} 個連結指定了標題，空白文件還沒有那些標題，建立後會變成「找不到標題」。",
        NoUndo => "不會覆蓋既有的檔案。建立檔案無法用 Ctrl+Z 復原。",
    }

    pub(crate) enum Outcome {
        Repaired { documents: usize, links: usize } => "已修復 {documents} 份文件中的 {links} 個連結",
        PartlyRepaired { documents: usize, links: usize, skipped: usize } =>
            "已修復 {documents} 份文件中的 {links} 個連結；{skipped} 份沒有更新",
        NotRepaired { error: Phrase } => "沒有修復連結：{error}",
        NotCreated { error: Phrase } => "沒有建立文件：{error}",
        LeftOut => "沒有更新的部分",
        Unchecked => "沒有勾選",
        Unwritable { count: usize } => "有 {count} 個連結的寫法無法自動改寫，請自己修改",
    }
}
