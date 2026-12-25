use super::messages;

messages! {
    pub(crate) enum Split {
        CollapseTip => {
            zh: "收起這一邊，分頁留著",
            en: "Close this side and keep the tab",
            ja: "こちら側を閉じる（タブは残ります）",
        },
        HeldByTwin => {
            zh: "同一個檔案在另一邊有未存的變更，儲存後這一邊才能編輯",
            en: "The same file has unsaved changes on the other side. Save them to edit this side.",
            ja: "同じファイルの未保存の変更が反対側にあります。保存すると、こちら側も編集できます。",
        },
    }
}
