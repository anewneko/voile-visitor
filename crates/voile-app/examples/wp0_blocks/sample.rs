use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const INDEX: &str = "# WP0 區塊編輯原型

這是**繁體中文**測試文件。點一下任一區塊即可編輯原始文字，按 Esc 或「完成」回到渲染。

## 連結

- [另一份文件](./other.md)
- [子資料夾的文件](sub/deep.md#深層)
- [大檔案（約 5000 行）](big.md)
- [超大檔案（約 20000 行）](huge.md)
- [CRLF 換行的文件](crlf.md)
- [不存在的文件](missing.md)
- [外部網址](https://example.com)
- 參考式連結：[另一份][other]

[other]: ./other.md

## 各種區塊

> 引言區塊：「瀏覽器之於 HTML，等於 voile-visitor 之於 MD。」

1. 有序清單
2. 第二項
   - 巢狀項目
   - 另一個巢狀項目

```rust
fn main() {

    let 書名 = \"ヴワル魔法図書館\";
}
```

| 欄位 | 說明 |
|------|------|
| 甲 | 中文表格 |
| 乙 | 第二列 |

行尾兩個空白代表換行
這一行應該在新的一行。

---

最後一段，結尾沒有多餘空行。
";

const OTHER: &str = "# 另一份文件

從首頁點連結過來。按上方「← 上一頁」回去。

- [回首頁](index.md)
- [子資料夾的文件](./sub/deep.md)
";

const DEEP: &str = "# 子資料夾

## 深層

相對路徑測試：[回到上一層的 other](../other.md)、[首頁](../index.md)。
";

pub fn prepare() -> io::Result<PathBuf> {
    prepare_in(&std::env::temp_dir().join("voile-wp0"))
}

pub fn prepare_in(dir: &Path) -> io::Result<PathBuf> {
    fs::create_dir_all(dir.join("sub"))?;
    fs::write(dir.join("index.md"), INDEX)?;
    fs::write(dir.join("other.md"), OTHER)?;
    fs::write(dir.join("sub").join("deep.md"), DEEP)?;
    fs::write(dir.join("crlf.md"), OTHER.replace('\n', "\r\n"))?;
    write_generated(&dir.join("big.md"), 5_000)?;
    write_generated(&dir.join("huge.md"), 20_000)?;
    Ok(dir.join("index.md"))
}

fn write_generated(path: &Path, target_lines: usize) -> io::Result<()> {
    fs::write(path, generate(target_lines))
}

pub fn generate(target_lines: usize) -> String {
    let mut text = String::from("# 大檔案測試\n\n[回首頁](index.md)\n\n");
    let mut section = 0usize;
    while text.lines().count() < target_lines {
        section += 1;
        let _ = write!(
            text,
            "## 第 {section} 節\n\n\
             這是第 {section} 節的段落，包含中文、English words 與數字 {section}。\
             段落要長一點，才能測試自動換行：圖書館裡的每一本書都是一份 Markdown 文件。\n\n\
             - 項目 {section}-1\n- 項目 {section}-2\n  - 巢狀 {section}\n\n\
             ```\nlet section = {section};\n\nprintln!(\"{{section}}\");\n```\n\n\
             > 引言 {section}\n\n"
        );
    }
    text
}

#[cfg(test)]
mod tests {
    use super::generate;

    #[test]
    fn generated_file_reaches_requested_line_count() {
        let text = generate(5_000);
        assert!(text.lines().count() >= 5_000);
    }
}
