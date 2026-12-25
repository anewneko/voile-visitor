use thiserror::Error;

use crate::language::Localized;

#[derive(Debug, Error)]
pub(super) enum Wording<'a> {
    #[error("未命名")]
    Untitled,
    #[error("本文已合併到 {link}")]
    MergedInto { link: &'a str },
}

impl Localized for Wording<'_> {}
