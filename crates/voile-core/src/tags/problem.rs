use thiserror::Error;

use crate::language::localized;

/// 標籤本身不能用的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum TagProblem {
    /// 去掉空白與 `#` 後沒有內容。
    #[error("是空的")]
    Blank,
    /// 含有換行或控制字元。
    #[error("含有換行或控制字元")]
    Control,
}

localized! {
    TagProblem {
        Blank => { en: "is empty", ja: "が空です" },
        Control => {
            en: "contains line breaks or control characters",
            ja: "に改行か制御文字が含まれています",
        },
    }
}

/// frontmatter 的 `tags`、`archived` 無法自動修改的原因。中文接在欄位名稱後面讀。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum FieldProblem {
    /// 認不出這種寫法。
    #[error("的寫法無法辨識")]
    Unrecognized,
    /// 認不出所在的 frontmatter。
    #[error("所在的 frontmatter 無法辨識")]
    Frontmatter,
    /// 值跨了好幾行。
    #[error("跨了好幾行")]
    SeveralLines,
    /// 同名的欄位不只一個。
    #[error("出現不只一次")]
    Repeated,
    /// 不是最上層的欄位。
    #[error("不在 frontmatter 的最上層")]
    Inner,
    /// 值不是清單或字串。
    #[error("不是清單或字串")]
    NotAList,
    /// 清單裡還有清單。
    #[error("是巢狀的清單")]
    NestedList,
    /// 行內清單（`[a, b]`）跨了好幾行。
    #[error("的行內清單跨了好幾行")]
    InlineListLines,
    /// 區塊清單（`- a`）的縮排不一致。
    #[error("的區塊清單縮排不一致")]
    ListIndent,
    /// 認不出清單的項目。
    #[error("的清單項目無法辨識")]
    ListItem,
    /// 找不到要修改的地方。
    #[error("沒有可以修改的地方")]
    NothingToChange,
    /// 改寫後讀回來的值不對，所以沒有採用。
    #[error("改寫後的結果和預期不符")]
    Mismatch,
}

localized! {
    FieldProblem {
        Unrecognized => { en: "its format can't be recognized", ja: "書き方を認識できない" },
        Frontmatter => {
            en: "its front matter can't be recognized",
            ja: "フロントマター自体を認識できない",
        },
        SeveralLines => { en: "it spans several lines", ja: "複数の行にまたがっている" },
        Repeated => { en: "it appears more than once", ja: "2 回以上書かれている" },
        Inner => {
            en: "it isn't at the top level of the front matter",
            ja: "フロントマターの最上位にない",
        },
        NotAList => { en: "it isn't a list or a string", ja: "リストでも文字列でもない" },
        NestedList => { en: "it is a nested list", ja: "入れ子のリストになっている" },
        InlineListLines => {
            en: "its inline list spans several lines",
            ja: "インラインのリストが複数の行にまたがっている",
        },
        ListIndent => {
            en: "its block list isn't indented consistently",
            ja: "ブロックのリストのインデントがそろっていない",
        },
        ListItem => { en: "a list item can't be recognized", ja: "リストの項目を認識できない" },
        NothingToChange => { en: "there is nothing in it to change", ja: "変更できる箇所がない" },
        Mismatch => {
            en: "the rewritten result isn't what was expected",
            ja: "書き換えた結果が想定と異なる",
        },
    }
}
