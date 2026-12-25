use super::messages;

messages! {
    pub(crate) enum Label {
        Edit => { zh: "編輯", en: "Edit", ja: "編集" },
        Locked => { zh: "鎖定", en: "Locked", ja: "ロック" },
        Source => { zh: "原始文字", en: "Source", ja: "ソース" },
    }

    pub(crate) enum Tip {
        Edit => {
            zh: "點區塊就能編輯（鎖定時按 Ctrl+E 切回）",
            en: "Click a block to edit it (when locked, press Ctrl+E to switch back)",
            ja: "ブロックをクリックして編集（ロック中は Ctrl+E で戻る）",
        },
        Locked => {
            zh: "點區塊不會進入編輯（Ctrl+E）",
            en: "Clicking a block doesn't start editing (Ctrl+E)",
            ja: "ブロックをクリックしても編集を始めない（Ctrl+E）",
        },
        Source => {
            zh: "直接修改整份 Markdown 原文",
            en: "Edit the whole document as Markdown text",
            ja: "Markdown の原文全体を直接編集",
        },
    }

    pub(crate) enum Notice {
        Locked => {
            zh: "此分頁已鎖定編輯（Ctrl+E 解除）",
            en: "Editing is locked in this tab (press Ctrl+E to unlock)",
            ja: "このタブの編集はロックされています（Ctrl+E で解除）",
        },
        Unlocked => {
            zh: "已解除鎖定，點區塊即可編輯",
            en: "Editing is unlocked. Click a block to edit it.",
            ja: "ロックを解除しました。ブロックをクリックすると編集できます。",
        },
        Editing => {
            zh: "已切回編輯，點區塊即可編輯",
            en: "Switched back to Edit. Click a block to edit it.",
            ja: "編集に戻りました。ブロックをクリックすると編集できます。",
        },
        Source => {
            zh: "原始文字：直接修改整份 Markdown（Ctrl+E 切到鎖定）",
            en: "Source: Edit the whole document as Markdown text (press Ctrl+E to lock)",
            ja: "ソース：Markdown の原文全体を直接編集します（Ctrl+E でロックに切り替え）",
        },
        OtherLocked { title: String } => {
            zh: "已鎖定分頁「{title}」的編輯",
            en: "Editing is locked in the tab \"{title}\"",
            ja: "タブ「{title}」の編集をロックしました",
        },
        OtherUnlocked { title: String } => {
            zh: "已解除分頁「{title}」的鎖定",
            en: "Editing is unlocked in the tab \"{title}\"",
            ja: "タブ「{title}」のロックを解除しました",
        },
        OtherSource { title: String } => {
            zh: "分頁「{title}」已切到原始文字",
            en: "The tab \"{title}\" switched to Source",
            ja: "タブ「{title}」をソースに切り替えました",
        },
    }
}
