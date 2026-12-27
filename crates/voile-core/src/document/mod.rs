//! 文件模型：一份 Markdown 的原始文字與它的頂層區塊。
//!
//! 原始文字是唯一真相。區塊只記錄種類與原始文字範圍；修改一律以範圍替換原始文字，
//! 再整份重新切分區塊，絕不從語法樹重新輸出 Markdown。

mod block;
mod error;
mod identity;
mod line_ending;
mod parse;
mod range;
mod task;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::fs;
use std::path::Path;

pub use block::{Block, BlockId, BlockKind};
pub use error::DocumentError;
pub use line_ending::LineEnding;
pub use range::SourceRange;

pub(crate) use parse::{content_start, markdown_options};

use identity::Previous;

/// 一份 Markdown 文件：原始文字（含 BOM、原本的換行）與切分出的頂層區塊。
#[derive(Debug, Clone)]
pub struct Document {
    source: String,
    blocks: Vec<Block>,
    index: HashMap<BlockId, usize>,
    line_ending: LineEnding,
    next_id: u64,
}

impl Document {
    /// 由原始文字建立文件。
    pub fn new(source: impl Into<String>) -> Self {
        let mut document = Self {
            source: String::new(),
            blocks: Vec::new(),
            index: HashMap::new(),
            line_ending: LineEnding::default(),
            next_id: 0,
        };
        document.set_source(source.into());
        document
    }

    /// 讀取檔案建立文件。內容必須是 UTF-8；BOM 與換行格式原樣保留。
    pub fn open(path: &Path) -> Result<Self, DocumentError> {
        crate::disk::reach(path);
        let bytes = fs::read(path).map_err(|source| DocumentError::Read {
            path: path.to_path_buf(),
            source,
        })?;
        let source = String::from_utf8(bytes).map_err(|error| DocumentError::InvalidUtf8 {
            path: path.to_path_buf(),
            valid_up_to: error.utf8_error().valid_up_to(),
        })?;
        Ok(Self::new(source))
    }

    /// 完整的原始文字。
    pub fn source(&self) -> &str {
        &self.source
    }

    /// 原始文字的主要換行格式（見 [`LineEnding::detect`]）。
    pub fn line_ending(&self) -> LineEnding {
        self.line_ending
    }

    /// 依原始文字順序排列的頂層區塊。
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// 依識別碼取得區塊。
    pub fn block(&self, id: BlockId) -> Option<&Block> {
        self.index_of(id).map(|index| &self.blocks[index])
    }

    /// 區塊在 [`Document::blocks`] 中的位置。
    pub fn index_of(&self, id: BlockId) -> Option<usize> {
        self.index.get(&id).copied()
    }

    /// 區塊的原始文字。
    pub fn block_text(&self, id: BlockId) -> Option<&str> {
        self.block(id)
            .map(|block| &self.source[block.range.to_range()])
    }

    /// 包含位元組偏移 `offset` 的區塊（區塊範圍的終點也算在內）；落在區塊之間的空白時為 `None`。
    pub fn block_at(&self, offset: usize) -> Option<&Block> {
        let after = self
            .blocks
            .partition_point(|block| block.range.start <= offset);
        let block = self.blocks.get(after.checked_sub(1)?)?;
        (offset <= block.range.end).then_some(block)
    }

    /// 與 `range` 重疊或相接的所有區塊（端點相接也算），依順序排列。
    pub fn blocks_touching(&self, range: SourceRange) -> &[Block] {
        let first = self
            .blocks
            .partition_point(|block| block.range.end < range.start);
        let last = self
            .blocks
            .partition_point(|block| block.range.start <= range.end);
        &self.blocks[first..last.max(first)]
    }

    /// 以 `text` 取代區塊的原始文字，並重新切分區塊。回傳新文字在原始文字中的範圍。
    ///
    /// 新文字可能讓區塊分裂、與相鄰區塊合併，或改變後面區塊的解讀（例如開啟一個沒有關閉的程式碼圍欄）。
    pub fn replace_block(&mut self, id: BlockId, text: &str) -> Result<SourceRange, DocumentError> {
        let range = self.block(id).ok_or(DocumentError::UnknownBlock(id))?.range;
        self.replace_range(range, text)
    }

    /// 以 `text` 取代任意範圍的原始文字，並重新切分區塊。回傳新文字在原始文字中的範圍。
    ///
    /// 範圍外的位元組完全不變。範圍超出文件或不在字元邊界上時回傳錯誤，文件不變。
    pub fn replace_range(
        &mut self,
        range: SourceRange,
        text: &str,
    ) -> Result<SourceRange, DocumentError> {
        let valid = range.start <= range.end
            && self.source.is_char_boundary(range.start)
            && self.source.is_char_boundary(range.end);
        if !valid {
            return Err(DocumentError::InvalidRange {
                start: range.start,
                end: range.end,
            });
        }
        let mut source = String::with_capacity(self.source.len() - range.len() + text.len());
        source.push_str(&self.source[..range.start]);
        source.push_str(text);
        source.push_str(&self.source[range.end..]);
        self.set_source(source);
        Ok(SourceRange::new(range.start, range.start + text.len()))
    }

    /// 以新的完整文字取代整份文件（例如檔案被外部修改後重新載入）。
    ///
    /// 原始文字沒有變動的區塊保留原本的識別碼。
    pub fn set_source(&mut self, source: String) {
        let parsed = parse::parse_blocks(&source);
        let previous = Previous {
            source: &self.source,
            blocks: &self.blocks,
        };
        let blocks = identity::assign_ids(&previous, &source, parsed, &mut self.next_id);
        self.index = blocks
            .iter()
            .enumerate()
            .map(|(index, block)| (block.id, index))
            .collect();
        self.line_ending = LineEnding::detect(&source);
        self.blocks = blocks;
        self.source = source;
    }
}
