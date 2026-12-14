use super::Document;

impl Document {
    /// 切換核取框後，`offset` 處那個字元要換成的文字。
    ///
    /// `offset` 是核取框 `[ ]`、`[x]`、`[X]` 中括號裡那個字元的位元組偏移：空白換成 `x`，
    /// `x`／`X` 換成空白。前一個字元不是 `[`、後一個字元不是 `]`，或那個字元不是空白／`x`／`X`
    /// 時回傳 `None`（例如文件已被修改，位置不再指向核取框）；`offset` 超出文件或不在字元邊界上也回傳 `None`。
    ///
    /// 只檢查這三個字元，不判斷是否位於清單項目中；核取框的位置由呼叫端解析 Markdown 取得。
    /// 要換的永遠只有 `offset` 起的一個位元組，其他位元組（含換行格式）不受影響。
    pub fn toggled_task_mark(&self, offset: usize) -> Option<&'static str> {
        let source = self.source.as_str();
        let open = offset.checked_sub(1)?;
        let close = offset.checked_add(1)?;
        if source.get(open..offset)? != "[" || source.get(close..close.checked_add(1)?)? != "]" {
            return None;
        }
        match source.get(offset..close)? {
            " " => Some("x"),
            "x" | "X" => Some(" "),
            _ => None,
        }
    }
}
