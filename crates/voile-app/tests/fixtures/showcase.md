---
title: 渲染預覽
tags: [voile, 測試]
---

# ヴワル魔法図書館：渲染預覽

這份文件用來確認 **WP2 渲染**的各種區塊。中文段落的換行
在原始碼中斷開，渲染時不應該多出空白；English words
across lines keep a space.

## 行內樣式

**粗體**、*斜體*、***粗斜體***、~~刪除線~~、`行內程式碼 inline code`、
*emphasis in English* 與 *中文強調*。連結：[另一份文件](./other.md)、
[帶錨點的連結](./guide.md#安裝步驟)、[同頁錨點](#表格)、<https://example.com>、
[參考式連結][wiki]、[大小寫不同的參考][WIKI]，以及腳註[^note]與第二個腳註[^2]。

強制換行：這一行結尾有兩個空白  
所以這裡換行。也可以用 HTML<br>換行。

![小惡魔的插圖](./koakuma.png)

### 第三層標題

#### 第四層標題

##### 第五層標題

###### 第六層標題

## 清單

- 第一項
- 第二項，含 `code` 與[連結](./list.md)
  - 巢狀第二層
    - 巢狀第三層
- 第三項

3. 從 3 開始的有序清單
4. 第二項
   1. 巢狀有序清單
   2. 第二個

- [x] 已完成的工作
- [ ] 尚未完成的工作
- [ ] 含**粗體**的工作

> 引言區塊：知識是唯一不會被偷走的財產。
>
> > 巢狀引言，內含 `code`。

---

## 程式碼

```rust
/// 文件模型
fn main() {
    let 書名 = "ヴワル魔法図書館"; // 中文註解
    println!("{書名} has {} books", 42);
}
```

```python
def greet(name: str) -> str:
    return f"你好，{name}"
```

```
沒有指定語言的程式碼區塊
plain text with 中文 mixed
```

```unknown-language
未知語言 fallback
```

    縮排式程式碼區塊
    indented code block

```text
這是一行非常長的程式碼，用來確認水平捲動：0123456789 abcdefghijklmnopqrstuvwxyz 0123456789 abcdefghijklmnopqrstuvwxyz
```

## 表格

| 書名 | 作者 | 冊數 |
|:-----|:----:|-----:|
| 魔導書 | 帕秋莉 | 1,024 |
| **粗體**書名 | `code` | 7 |
| [連結](./book.md) | ~~刪除~~ | 0 |

<div align="center">HTML 區塊以淡色原文顯示</div>

[^note]: 腳註內容，可以有 **粗體** 與 [連結](./note.md)。
[^2]: 第二個腳註。

[wiki]: https://zh.wikipedia.org/wiki/Markdown
