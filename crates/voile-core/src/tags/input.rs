const SEPARATORS: [char; 3] = [',', '，', '、'];

/// 把使用者在標籤輸入框打的文字分成多個標籤。
///
/// 空白（含全形空白）、`,`、`，`、`、` 分隔多個標籤；雙引號（`"…"` 或 `「…」`）包住的部分是一個
/// 標籤，可以含空白與分隔符號。引號沒有閉合時，從引號到結尾都算同一個標籤。去掉每個標籤開頭的
/// `#` 與前後空白，空的略過；引號本身不會成為標籤的一部分。
pub fn split_tags(input: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut current = String::new();
    let mut closing: Option<char> = None;
    for ch in input.chars() {
        match closing {
            Some(end) if ch == end => {
                finish(&mut current, &mut found);
                closing = None;
            }
            None if ch == '"' || ch == '「' => {
                finish(&mut current, &mut found);
                closing = Some(if ch == '"' { '"' } else { '」' });
            }
            None if ch.is_whitespace() || SEPARATORS.contains(&ch) => {
                finish(&mut current, &mut found);
            }
            _ => current.push(ch),
        }
    }
    finish(&mut current, &mut found);
    found
}

fn finish(word: &mut String, found: &mut Vec<String>) {
    let tag = word.trim().trim_start_matches('#').trim();
    if !tag.is_empty() {
        found.push(tag.to_owned());
    }
    word.clear();
}
