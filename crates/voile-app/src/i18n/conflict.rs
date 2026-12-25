use super::{List, Phrase, counted, messages};

messages! {
    pub(crate) enum Unsaved {
        Title { name: String } => {
            zh: "「{name}」有未存的變更",
            en: "\"{name}\" has unsaved changes",
            ja: "「{name}」に未保存の変更があります",
        },
        Detail => {
            zh: "關閉前要怎麼處理？",
            en: "What do you want to do with them before closing?",
            ja: "閉じる前に、変更をどうしますか？",
        },
        Note => {
            zh: "保留草稿：下次開啟這個檔案時還原。捨棄：未存的變更會消失。",
            en: "Keep draft: Your changes are restored the next time you open this file. \
                 Discard: Your unsaved changes are lost.",
            ja: "下書きを残す：次にこのファイルを開いたときに復元します。破棄：未保存の変更は失われます。",
        },
    }

    pub(crate) enum Changed {
        Title => {
            zh: "檔案在你編輯期間被修改過",
            en: "The file was modified while you were editing",
            ja: "編集中にファイルが変更されました",
        },
        Detail { name: String } => {
            zh: "「{name}」已被其他程式（例如 AI）修改。要保留哪一份？",
            en: "\"{name}\" was modified by another app, such as an AI tool. Which version do \
                 you want to keep?",
            ja: "「{name}」が別のアプリ（AI など）によって変更されました。どちらを残しますか？",
        },
    }

    pub(crate) enum Gone {
        Title => {
            zh: "檔案已不存在",
            en: "The file no longer exists",
            ja: "ファイルが存在しなくなりました",
        },
        Detail { name: String } => {
            zh: "「{name}」可能已被移動、改名或刪除。",
            en: "\"{name}\" may have been moved, renamed, or deleted.",
            ja: "「{name}」は、移動、名前の変更、または削除された可能性があります。",
        },
    }

    pub(crate) enum StaleDraft {
        Title => {
            zh: "上次未存的變更與檔案不符",
            en: "Your unsaved changes from last time don't match the file",
            ja: "前回保存しなかった変更がファイルと一致しません",
        },
        Detail { name: String } => {
            zh: "「{name}」在你上次編輯後被其他程式修改過。",
            en: "\"{name}\" was modified by another app after you last edited it.",
            ja: "「{name}」は、前回の編集の後に別のアプリで変更されました。",
        },
        Note => {
            zh: "目前顯示的是檔案現在的內容，選擇之前不能編輯。",
            en: "The current content of the file is shown. You can't edit it until you choose.",
            ja: "現在のファイルの内容を表示しています。選択するまで編集できません。",
        },
    }

    pub(crate) enum Moving {
        Title => {
            zh: "改名／移動文件",
            en: "Rename or move document",
            ja: "ドキュメントの名前の変更／移動",
        },
        Detail { from: String, to: String, documents: usize, links: usize } => {
            zh: "把 {from} 移到 {to}，並更新 {documents} 份文件中的 {links} 個連結。",
            en: "Move {from} to {to}, and update {changed} in {places}." with (
                changed = counted(links, "link", "links"),
                places = counted(documents, "document", "documents"),
            ),
            ja: "{from} を {to} に移動し、{documents} 件のドキュメントにある {links} 件のリンクを\
                 更新します。",
        },
        Unreadable { count: usize, names: List<String> } => {
            zh: "另有 {count} 份文件連到它，但無法讀取，不會更新：{names}",
            en: if one(count) "1 more document links to it, but it couldn't be read and won't be \
                 updated: {names}"
                else "{count} more documents link to it, but they couldn't be read and won't be \
                 updated: {names}",
            ja: "ほかに {count} 件のドキュメントがリンクしていますが、読み取れないため更新されません：\
                 {names}",
        },
    }

    pub(crate) enum Answer {
        Save => { zh: "儲存", en: "Save", ja: "保存" },
        KeepDraft => { zh: "保留草稿", en: "Keep draft", ja: "下書きを残す" },
        Discard => { zh: "捨棄", en: "Discard", ja: "破棄" },
        KeepMine => {
            zh: "保留我的（覆蓋檔案）",
            en: "Keep mine (overwrite the file)",
            ja: "自分の編集を残す（ファイルを上書き）",
        },
        TakeFile => {
            zh: "採用檔案的（捨棄我的編輯）",
            en: "Use the file's version (discard my edits)",
            ja: "ファイルの内容を使う（自分の編集を破棄）",
        },
        Recreate => {
            zh: "在原路徑重新建立",
            en: "Create it again at the original path",
            ja: "元のパスに作成し直す",
        },
        UseDraft => { zh: "使用我的草稿", en: "Use my draft", ja: "自分の下書きを使う" },
        DropDraft => {
            zh: "採用檔案的（刪除草稿）",
            en: "Use the file's version (delete the draft)",
            ja: "ファイルの内容を使う（下書きを削除）",
        },
        Move => { zh: "移動", en: "Move", ja: "移動" },
        Compare => { zh: "比對…", en: "Compare…", ja: "比較…" },
        Cancel => { zh: "取消", en: "Cancel", ja: "キャンセル" },
    }

    pub(crate) enum Comparison {
        Title { name: String } => {
            zh: "比對「{name}」",
            en: "Compare \"{name}\"",
            ja: "「{name}」を比較",
        },
        Help => {
            zh: "左邊是我的版本（含分頁裡未存的變更），右邊是檔案目前的版本。\
                 每段差異選一邊，全部選好後按「套用合併結果」：結果會放回分頁，可以再編輯，\
                 確認後按 Ctrl+S 儲存。",
            en: "My version, on the left, includes unsaved changes in the tab. The current \
                 version of the file is on the right. Choose a side for each change, then \
                 click \"Apply merged result\". The result goes back into the tab, where you can \
                 keep editing it. Press Ctrl+S to save it when it looks right.",
            ja: "左は自分のバージョン（タブの未保存の変更を含む）、右はファイルの現在のバージョンです。\
                 差分ごとにどちらかを選び、すべて選んだら「マージ結果を適用」を押してください。結果は\
                 タブに戻り、続けて編集できます。確認してから Ctrl+S で保存してください。",
        },
        Same => {
            zh: "兩個版本的內容相同（可能只有換行格式不同）。",
            en: "The two versions have the same content (only the line endings may differ).",
            ja: "2 つのバージョンの内容は同じです（改行の形式だけが違う可能性があります）。",
        },
        Progress { total: usize, chosen: usize } => {
            zh: "共 {total} 段差異，已選 {chosen} 段",
            en: "{changes}, {chosen} chosen" with (changes = counted(total, "change", "changes")),
            ja: "差分 {total} 個、選択済み {chosen} 個",
        },
        AllLeft => { zh: "全部採用左邊", en: "Use left for all", ja: "すべて左を使う" },
        AllRight => { zh: "全部採用右邊", en: "Use right for all", ja: "すべて右を使う" },
        Apply => { zh: "套用合併結果", en: "Apply merged result", ja: "マージ結果を適用" },
        Mine => { zh: "我的版本（左）", en: "My version (left)", ja: "自分のバージョン（左）" },
        Theirs => {
            zh: "檔案目前的版本（右）",
            en: "Current version of the file (right)",
            ja: "ファイルの現在のバージョン（右）",
        },
        Hidden { lines: usize } => {
            zh: "⋯ 相同的 {lines} 行 ⋯",
            en: "⋯ {same} ⋯" with (same = counted(lines, "identical line", "identical lines")),
            ja: "⋯ 同じ内容の {lines} 行 ⋯",
        },
        Hunk { number: usize } => { zh: "第 {number} 段", en: "Change {number}", ja: "差分 {number}" },
        Absent => {
            zh: "（這一邊沒有這段）",
            en: "(This part isn't on this side)",
            ja: "（こちら側にはこの部分がありません）",
        },
        TakeLeft => { zh: "採用左邊", en: "Use left", ja: "左を使う" },
        TakeRight => { zh: "採用右邊", en: "Use right", ja: "右を使う" },
        TookLeft => { zh: "已採用左邊", en: "Using left", ja: "左を使用" },
        TookRight => { zh: "已採用右邊", en: "Using right", ja: "右を使用" },
    }

    pub(crate) enum Notice {
        CannotCompare { error: Phrase } => {
            zh: "無法比對：{error}",
            en: "Couldn't compare: {error}",
            ja: "比較できませんでした：{error}",
        },
        Merged { path: String } => {
            zh: "已套用合併結果，確認後按 Ctrl+S 儲存：{path}",
            en: "Applied the merged result. Check it, then press Ctrl+S to save: {path}",
            ja: "マージ結果を適用しました。確認してから Ctrl+S で保存してください：{path}",
        },
        MergedSame { path: String } => {
            zh: "合併結果和檔案相同，不必儲存：{path}",
            en: "The merged result is the same as the file, so there is nothing to save: {path}",
            ja: "マージ結果はファイルと同じため、保存は不要です：{path}",
        },
        MergedWithoutDraft { error: Phrase } => {
            zh: "已套用合併結果，但{error}",
            en: "Applied the merged result, but there was a problem with the draft: {error}",
            ja: "マージ結果を適用しましたが、下書きに問題があります：{error}",
        },
    }
}
