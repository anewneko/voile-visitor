use super::{List, Phrase, untranslated};

untranslated! {
    pub(crate) enum Unsaved {
        Title { name: String } => "「{name}」有未存的變更",
        Detail => "關閉前要怎麼處理？",
        Note => "保留草稿：下次開啟這個檔案時還原。捨棄：未存的變更會消失。",
    }

    pub(crate) enum Changed {
        Title => "檔案在你編輯期間被修改過",
        Detail { name: String } => "「{name}」已被其他程式（例如 AI）修改。要保留哪一份？",
    }

    pub(crate) enum Gone {
        Title => "檔案已不存在",
        Detail { name: String } => "「{name}」可能已被移動、改名或刪除。",
    }

    pub(crate) enum StaleDraft {
        Title => "上次未存的變更與檔案不符",
        Detail { name: String } => "「{name}」在你上次編輯後被其他程式修改過。",
        Note => "目前顯示的是檔案現在的內容，選擇之前不能編輯。",
    }

    pub(crate) enum Moving {
        Title => "改名／移動文件",
        Detail { from: String, to: String, documents: usize, links: usize } =>
            "把 {from} 移到 {to}，並更新 {documents} 份文件中的 {links} 個連結。",
        Unreadable { count: usize, names: List<String> } =>
            "另有 {count} 份文件連到它，但無法讀取，不會更新：{names}",
    }

    pub(crate) enum Answer {
        Save => "儲存",
        KeepDraft => "保留草稿",
        Discard => "捨棄",
        KeepMine => "保留我的（覆蓋檔案）",
        TakeFile => "採用檔案的（捨棄我的編輯）",
        Recreate => "在原路徑重新建立",
        UseDraft => "使用我的草稿",
        DropDraft => "採用檔案的（刪除草稿）",
        Move => "移動",
        Compare => "比對…",
        Cancel => "取消",
    }

    pub(crate) enum Comparison {
        Title { name: String } => "比對「{name}」",
        Help => "左邊是我的版本（含分頁裡未存的變更），右邊是檔案目前的版本。\
                 每段差異選一邊，全部選好後按「套用合併結果」：結果會放回分頁，可以再編輯，\
                 確認後按 Ctrl+S 儲存。",
        Same => "兩個版本的內容相同（可能只有換行格式不同）。",
        Progress { total: usize, chosen: usize } => "共 {total} 段差異，已選 {chosen} 段",
        AllLeft => "全部採用左邊",
        AllRight => "全部採用右邊",
        Apply => "套用合併結果",
        Mine => "我的版本（左）",
        Theirs => "檔案目前的版本（右）",
        Hidden { lines: usize } => "⋯ 相同的 {lines} 行 ⋯",
        Hunk { number: usize } => "第 {number} 段",
        Absent => "（這一邊沒有這段）",
        TakeLeft => "採用左邊",
        TakeRight => "採用右邊",
        TookLeft => "已採用左邊",
        TookRight => "已採用右邊",
    }

    pub(crate) enum Notice {
        CannotCompare { error: Phrase } => "無法比對：{error}",
        Merged { path: String } => "已套用合併結果，確認後按 Ctrl+S 儲存：{path}",
        MergedSame { path: String } => "合併結果和檔案相同，不必儲存：{path}",
        MergedWithoutDraft { error: Phrase } => "已套用合併結果，但{error}",
    }
}
