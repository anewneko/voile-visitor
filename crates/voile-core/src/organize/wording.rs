use thiserror::Error;

use crate::language::localized;

#[derive(Debug, Error)]
pub(super) enum Wording<'a> {
    #[error("未命名")]
    Untitled,
    #[error("本文已合併到 {link}")]
    MergedInto { link: &'a str },
}

localized! {
    Wording<'_> {
        Untitled => { en: "Untitled", ja: "無題" },
        MergedInto { link } => {
            en: "This document was merged into {link}",
            ja: "このドキュメントは {link} に結合されました",
        },
    }
}
