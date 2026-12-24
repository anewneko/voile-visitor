//! 給 MCP 的局部修改：把一段文字換成另一段、在一節的結尾加入內容、建立新文件。
//!
//! 修改依 AI 讀得到的內容（遮蔽防窺後的文字，見 [`crate::privacy::Masked`]）描述，套用到原文；
//! 沒有修改的部分逐位元組不變（含 BOM、換行格式、檔尾有無換行）。會影響防窺的修改一律拒絕。
//!
//! 錯誤訊息只引用呼叫端給的參數和遮蔽後的文字：`old_text` 剛好是防窺的內容時，結果和文件裡沒有這段
//! 文字完全相同，AI 才不能用它一次次猜測。
//!
//! 沒有整份覆寫。寫入時檔案必須仍是讀取時的那一版（[`Stamp`]），否則拒絕，不覆蓋使用者的修改。

mod create;
mod error;
mod file;
mod section;
mod text;

#[cfg(test)]
mod tests;

pub use create::{create, new_path};
pub use error::AmendError;
pub use file::{Snapshot, Stamp, read, write};
pub use section::append_to_section;
pub use text::replace_text;
