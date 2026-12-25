use std::fmt::Display;

/// 英文帶數量的名詞，例如 `1 document`、`3 documents`。
pub(super) fn counted<N>(count: &N, one: &str, many: &str) -> String
where
    N: Display + PartialEq + From<u8>,
{
    let noun = if is_one(count) { one } else { many };
    format!("{count} {noun}")
}

/// 數量是不是要用單數的 1；0 用複數。
pub(super) fn is_one<N: PartialEq + From<u8>>(count: &N) -> bool {
    *count == N::from(1)
}

#[cfg(test)]
mod tests {
    use voile_core::language::{Language, LanguageChoice};

    use super::counted;
    use crate::i18n::{apply, messages};

    messages! {
        enum Sample {
            Found { count: usize, links: u64 } => {
                zh: "{count} 份文件、{links} 個連結",
                en: "Found {documents} with {links}" with (
                    documents = counted(count, "document", "documents"),
                    links = counted(links, "link", "links"),
                ),
                ja: "ドキュメント {count} 件、リンク {links} 件",
            },
            Deleted { count: usize, name: String } => {
                zh: "已從「{name}」刪除 {count} 個檔案",
                en: if one(count) "1 file was deleted from \"{name}\""
                    else "{count} files were deleted from \"{name}\"",
                ja: "「{name}」から {count} 件のファイルを削除しました",
            },
        }
    }

    fn found(count: usize, links: u64) -> String {
        Sample::Found { count, links }.to_string()
    }

    fn deleted(count: usize) -> String {
        let name = "Notes".to_owned();
        Sample::Deleted { count, name }.to_string()
    }

    #[test]
    fn only_one_is_singular() {
        assert_eq!(counted(&0_usize, "document", "documents"), "0 documents");
        assert_eq!(counted(&1_usize, "document", "documents"), "1 document");
        assert_eq!(counted(&2_u64, "library", "libraries"), "2 libraries");
        assert_eq!(counted(&21_u16, "match", "matches"), "21 matches");
    }

    #[test]
    fn english_messages_follow_the_count() {
        apply(LanguageChoice::Fixed(Language::English));
        assert_eq!(found(1, 0), "Found 1 document with 0 links");
        assert_eq!(found(3, 1), "Found 3 documents with 1 link");
        assert_eq!(deleted(1), "1 file was deleted from \"Notes\"");
        assert_eq!(deleted(0), "0 files were deleted from \"Notes\"");
        assert_eq!(deleted(2), "2 files were deleted from \"Notes\"");
    }

    #[test]
    fn chinese_and_japanese_do_not_change_with_the_count() {
        assert_eq!(found(1, 2), "1 份文件、2 個連結");
        assert_eq!(deleted(1), "已從「Notes」刪除 1 個檔案");
        apply(LanguageChoice::Fixed(Language::Japanese));
        assert_eq!(found(1, 2), "ドキュメント 1 件、リンク 2 件");
        assert_eq!(deleted(1), "「Notes」から 1 件のファイルを削除しました");
    }
}
