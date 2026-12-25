use super::untranslated;

untranslated! {
    pub(crate) enum Empty {
        Start => "空白文件，點這裡開始輸入",
        Locked => "空白文件。此分頁已鎖定編輯（Ctrl+E 解除）",
    }
}
