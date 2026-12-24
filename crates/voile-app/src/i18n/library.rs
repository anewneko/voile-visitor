use super::messages;

messages! {
    pub(crate) enum AccessMark {
        Label => "AI",
        ReadOnlyTip => "AI 可以經 MCP 讀取這個書庫，不能修改",
        EditableTip => "AI 可以經 MCP 讀取和修改這個書庫",
    }
}
