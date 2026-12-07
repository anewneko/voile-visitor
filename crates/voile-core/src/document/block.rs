use super::range::SourceRange;

/// 區塊識別碼。
///
/// 在同一份 [`Document`](super::Document) 內唯一。重新解析後，原始文字沒有變動的區塊保留原本的識別碼；
/// 被編輯的區塊由編輯後同位置的第一個區塊沿用。識別碼只存在記憶體中，重新開檔後會重新編號，
/// 不可寫入檔案或跨次啟動使用。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BlockId(pub(super) u64);

/// 區塊種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlockKind {
    /// 文件開頭的 frontmatter（`---` 包住的 YAML 或 `+++` 包住的 TOML）。
    Frontmatter,
    /// 標題，`level` 為 1～6。
    Heading {
        /// 標題層級（`#` 的數量，或 setext 標題的 1、2）。
        level: u8,
    },
    /// 段落。
    Paragraph,
    /// 清單（含所有巢狀內容）。
    List {
        /// 是否為有序清單。
        ordered: bool,
    },
    /// 引言（含所有巢狀內容）。
    BlockQuote,
    /// 程式碼區塊。
    CodeBlock {
        /// `true` 為圍欄式（```` ``` ```` 或 `~~~`），`false` 為縮排式。
        fenced: bool,
    },
    /// 表格。
    Table,
    /// 分隔線。
    ThematicBreak,
    /// HTML 區塊。
    Html,
    /// 腳註定義（`[^1]: ...`）。
    FootnoteDefinition,
    /// 參考式連結定義（`[ref]: url`），相鄰的多行合為一個區塊。
    LinkDefinitions,
    /// 解析器產生、但不屬於上述種類的頂層內容。
    Other,
}

/// 文件中的一個頂層區塊：種類與它在原始文字中的範圍。
///
/// 範圍不含結尾的換行，也不含前後的空行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub(super) id: BlockId,
    pub(super) kind: BlockKind,
    pub(super) range: SourceRange,
    pub(super) heading_text: Option<String>,
}

impl Block {
    /// 識別碼。
    pub fn id(&self) -> BlockId {
        self.id
    }

    /// 種類。
    pub fn kind(&self) -> BlockKind {
        self.kind
    }

    /// 在原始文字中的範圍。
    pub fn range(&self) -> SourceRange {
        self.range
    }

    /// 標題的純文字（去掉 `#`、強調、連結等標記），供產生錨點使用；不是標題時為 `None`。
    pub fn heading_text(&self) -> Option<&str> {
        self.heading_text.as_deref()
    }
}
