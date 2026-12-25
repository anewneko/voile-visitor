use super::{Phrase, messages};

messages! {
    pub(crate) enum Common {
        Cancel => { zh: "取消", en: "Cancel", ja: "キャンセル" },
        Folder => { zh: "位置", en: "Location", ja: "場所" },
        Position => { zh: "位置", en: "Position", ja: "位置" },
        Archived => { zh: "已歸檔", en: "Archived", ja: "アーカイブ済み" },
        IncludeArchived => {
            zh: "包含已歸檔",
            en: "Include archived",
            ja: "アーカイブ済みを含める",
        },
        NoBackground => {
            zh: "無法啟動背景工作",
            en: "Couldn't start a background task",
            ja: "バックグラウンド処理を開始できませんでした",
        },
        IndexLater { error: Phrase } => {
            zh: "書庫索引稍後才會更新（{error}）",
            en: "the library index will be updated later: {error}",
            ja: "ライブラリのインデックスは後で更新されます：{error}",
        },
        IndexLaterNote { error: Phrase } => {
            zh: "書庫索引稍後才會更新：{error}",
            en: "The library index will be updated later: {error}",
            ja: "ライブラリのインデックスは後で更新されます：{error}",
        },
        Because { name: String, reason: Phrase } => {
            zh: "{name}：{reason}",
            en: "{name}: {reason}",
            ja: "{name}：{reason}",
        },
        Bullet { line: Phrase } => { zh: "・{line}", en: "• {line}", ja: "・{line}" },
    }

    pub(crate) enum Notice {
        OpenedInBackground { path: String } => {
            zh: "已在背景分頁開啟：{path}",
            en: "Opened in a background tab: {path}",
            ja: "バックグラウンドのタブで開きました：{path}",
        },
        DocumentGone { path: String } => {
            zh: "找不到這份文件，可能已被移動、改名或刪除：{path}",
            en: "Couldn't find this document. It may have been moved, renamed, or deleted: {path}",
            ja: "ドキュメントが見つかりません。移動、名前の変更、または削除された可能性があります：{path}",
        },
    }

    pub(crate) enum Blocked {
        PromptBeforeDelete => {
            zh: "請先處理分頁上的詢問卡片，再刪除",
            en: "Respond to the prompt in the tab before deleting",
            ja: "タブの確認メッセージに答えてから削除してください",
        },
        PromptBeforeRename => {
            zh: "請先處理分頁上的詢問卡片，再重新命名",
            en: "Respond to the prompt in the tab before renaming",
            ja: "タブの確認メッセージに答えてから名前を変更してください",
        },
        UnsavedBeforeDelete { name: String } => {
            zh: "「{name}」有未存的變更，請先儲存或捨棄後再刪除",
            en: "\"{name}\" has unsaved changes. Save or discard them before deleting.",
            ja: "「{name}」に未保存の変更があります。保存または破棄してから削除してください。",
        },
        UnsavedBeforeRename { name: String } => {
            zh: "「{name}」有未存的變更，請先儲存或捨棄後再重新命名",
            en: "\"{name}\" has unsaved changes. Save or discard them before renaming.",
            ja: "「{name}」に未保存の変更があります。保存または破棄してから名前を変更してください。",
        },
        UnsavedBeforeMove { name: String } => {
            zh: "「{name}」有未存的變更，請先儲存或捨棄後再改名／移動",
            en: "\"{name}\" has unsaved changes. Save or discard them before renaming or moving.",
            ja: "「{name}」に未保存の変更があります。保存または破棄してから名前の変更／移動をしてください。",
        },
        DraftBeforeDelete { path: String } => {
            zh: "{path} 有未存的草稿，請先開啟並儲存或捨棄後再刪除",
            en: "{path} has an unsaved draft. Open it and save or discard the draft before deleting.",
            ja: "{path} に未保存の下書きがあります。開いて保存または破棄してから削除してください。",
        },
        DraftBeforeRename { path: String } => {
            zh: "{path} 有未存的草稿，請先開啟並儲存或捨棄後再重新命名",
            en: "{path} has an unsaved draft. Open it and save or discard the draft before renaming.",
            ja: "{path} に未保存の下書きがあります。開いて保存または破棄してから名前を変更してください。",
        },
        DraftBeforeMove { path: String } => {
            zh: "{path} 有未存的草稿，請先開啟並儲存或捨棄後再改名／移動",
            en: "{path} has an unsaved draft. Open it and save or discard the draft before \
                 renaming or moving.",
            ja: "{path} に未保存の下書きがあります。開いて保存または破棄してから名前の変更／移動を\
                 してください。",
        },
    }
}
