use super::messages;

messages! {
    pub(crate) enum Empty {
        Start => {
            zh: "空白文件，點這裡開始輸入",
            en: "This document is blank. Click here to start typing.",
            ja: "空のドキュメントです。ここをクリックすると入力できます。",
        },
        Locked => {
            zh: "空白文件。此分頁已鎖定編輯（Ctrl+E 解除）",
            en: "This document is blank. Editing is locked in this tab (press Ctrl+E to unlock).",
            ja: "空のドキュメントです。このタブの編集はロックされています（Ctrl+E で解除）。",
        },
    }
}
