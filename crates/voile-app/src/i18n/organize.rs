use super::{List, Phrase, untranslated};

untranslated! {
    pub(crate) enum Menu {
        MoveSelection => "搬移選取的段落…",
        MoveBlock => "搬移這個段落…",
        MoveSection => "搬移這一節…",
        Split => "拆分這份文件…",
        Merge => "把其他文件合併到這裡…",
    }

    pub(crate) enum Refusal {
        NoDocument => "沒有開啟的文件可以整理",
        NotInLibrary =>
            "只有書庫內的文件可以搬移段落、拆分或合併（按「⋯」→「書庫」新增書庫）",
        PromptOpen => "請先處理分頁上的詢問卡片",
        Editing => "請先離開編輯（按 Esc），再搬移、拆分或合併",
        Source => "請先從原始文字切回編輯或鎖定，再搬移、拆分或合併",
        NoSelection => "請先選取要搬移的段落",
        NoHeadings => "這份文件沒有標題，無法拆分",
        TooFew => "請至少選 2 份文件再合併",
        OtherLibrary => "只能合併同一個書庫內的文件",
        Held { path: String } => "{path} 有未存的變更或草稿，請先儲存或捨棄後再操作",
    }

    pub(crate) enum Organize {
        Moving => "搬移段落",
        Splitting => "拆分文件",
        Merging => "合併文件",
        Planning => "正在計算會改動的檔案與連結…",
        Running => "正在寫入…",
        Unfinished => "已完成，但有些項目沒有處理完：",
        Failed => "無法進行",
        Close => "關閉",
        Back => "返回",
        Next => "下一步",
        Filter => "篩選：標題或路徑…",
        NothingFound => "沒有符合的文件",
    }

    pub(crate) enum Move {
        Scope => "要搬的範圍",
        Selection { blocks: usize } => "選取的 {blocks} 個區塊",
        Section { title: String, blocks: usize } => "整節「{title}」（{blocks} 個區塊）",
        Target => "搬到哪裡",
        ExistingDocument => "書庫內的文件",
        NewDocument => "新文件…",
        NewPath => "新文件的路徑（相對於書庫根目錄）",
        NewPathInput => "資料夾/檔名.md",
        AtStart => "文件開頭",
        AtEnd => "文件結尾",
        AfterHeading { indent: String, title: String } => "{indent}「{title}」之後",
        SectionEnd { indent: String, title: String } => "{indent}「{title}」這一節的最後",
    }

    pub(crate) enum Split {
        Level => "依哪一層標題拆分",
        ByLevel { level: u8, sections: usize } => "依 {level} 級標題（{sections} 節）",
        NewDocuments => "新文件",
        Folder { path: String } => "放在 {path}",
        Name => "檔名",
        Note => "原檔保留前言，被拆走的各節換成連到新文件的清單。",
    }

    pub(crate) enum Merge {
        Order => "合併的順序",
        FirstRow { number: usize, title: String, place: String } =>
            "{number}. {title}　{place}（合併到這份）",
        Row { number: usize, title: String, place: String } => "{number}. {title}　{place}",
        MoveUp => "往上移",
        MoveDown => "往下移",
        LeaveOut => "不合併這份文件",
        Add => "加入其他文件（點一下加到最後）",
        Demote => "被併入文件的標題層級各下移一層",
        Redirect =>
            "保留被併入的原檔，內容換成一行連到新位置的轉址（不勾則把原檔移到資源回收筒）",
    }

    pub(crate) enum Confirm {
        Changes => "會改動這些檔案",
        Change { path: String, what: Effect } => "・{path}：{what}",
        ChangeAndRelink { path: String, what: Effect, links: usize } =>
            "・{path}：{what}，改 {links} 個連結",
        Total { documents: usize, links: usize } =>
            "總計更新 {documents} 份文件中的 {links} 個連結。",
        Warnings => "請注意",
        Unreadable { path: String, reason: Phrase } => "・無法讀取、不會更新：{path}（{reason}）",
        NoUndo => "這個操作無法用 Ctrl+Z 復原；已開分頁的復原紀錄會因重新載入而清掉。",
        Move => "搬移",
        Split => "拆分",
        Merge => "合併",
    }

    pub(crate) enum Effect {
        Created => "建立",
        Receives { blocks: usize } => "移入 {blocks} 個區塊",
        Gives { blocks: usize } => "移出 {blocks} 個區塊",
        Lists { sections: usize } => "{sections} 節換成連到新文件的清單",
        Absorbs { documents: usize } => "併入 {documents} 份文件",
        Redirect => "內容換成轉址",
        Deleted => "移到資源回收筒",
        Relinked { links: usize } => "改 {links} 個連結",
    }

    pub(crate) enum Warning {
        Dangling { path: String, labels: List<String> } =>
            "・被搬走的段落用到 {labels} 的定義，但定義留在 {path}（不會自動處理）",
        DroppedFields { path: String, fields: List<String> } =>
            "・{path} 的 frontmatter 欄位 {fields} 會被捨棄（標籤會併入第一份）",
        TagsNotMerged { reason: Phrase } => "・標籤無法併入第一份文件：{reason}",
        LowestLevel { path: String } => "・{path} 有六級標題，下移後仍是六級",
        UnknownAnchors { path: String, dests: List<String> } =>
            "・{path} 的連結 {dests} 找不到對應的標題，只更新路徑",
    }

    pub(crate) enum Outcome {
        Moved { blocks: usize, documents: usize, links: usize } =>
            "已搬移 {blocks} 個段落，更新了 {documents} 份文件中的 {links} 個連結",
        Split { sections: usize, documents: usize, links: usize } =>
            "已拆成 {sections} 份新文件，更新了 {documents} 份文件中的 {links} 個連結",
        Merged { merged: usize, documents: usize, links: usize } =>
            "已把 {merged} 份文件合成一份，更新了 {documents} 份文件中的 {links} 個連結",
        Recycled { count: usize } => "{count} 份原檔已移到資源回收筒",
        Kept { count: usize } => "{count} 份原檔還在原處",
        Destroyed { count: usize } => "{count} 份原檔已直接刪除",
        Skipped { count: usize } => "{count} 份文件沒有更新",
        KeptBecause { path: String, reason: Phrase } => "原檔還在 {path}：{reason}",
        SkippedBecause { path: String, reason: Phrase } => "沒有更新 {path}：{reason}",
    }
}
