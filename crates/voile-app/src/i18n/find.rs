use super::untranslated;

untranslated! {
    pub(crate) enum Find {
        Input => "在頁面中尋找",
        Position { current: usize, total: usize } => "第 {current}／{total} 處",
        Nothing => "找不到",
        Previous => "上一處（Shift+Enter、Shift+F3）",
        Next => "下一處（Enter、F3）",
        Close => "關閉搜尋列（Esc）",
        NotInSource => "原始文字不能頁內搜尋，請先切回「編輯」或「鎖定」",
    }
}
