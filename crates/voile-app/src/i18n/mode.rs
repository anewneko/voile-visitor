use super::messages;

messages! {
    pub(crate) enum Label {
        Edit => "編輯",
        Locked => "鎖定",
        Source => "原始文字",
    }

    pub(crate) enum Tip {
        Edit => "點區塊就能編輯（鎖定時按 Ctrl+E 切回）",
        Locked => "點區塊不會進入編輯（Ctrl+E）",
        Source => "直接修改整份 Markdown 原文",
    }

    pub(crate) enum Notice {
        Locked => "此分頁已鎖定編輯（Ctrl+E 解除）",
        Unlocked => "已解除鎖定，點區塊即可編輯",
        Editing => "已切回編輯，點區塊即可編輯",
        Source => "原始文字：直接修改整份 Markdown（Ctrl+E 切到鎖定）",
        OtherLocked { title: String } => "已鎖定分頁「{title}」的編輯",
        OtherUnlocked { title: String } => "已解除分頁「{title}」的鎖定",
        OtherSource { title: String } => "分頁「{title}」已切到原始文字",
    }
}
