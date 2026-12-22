use crate::tags::split_tags;

#[test]
fn splits_on_spaces_and_commas() {
    assert_eq!(
        split_tags("讀書  rust,筆記，魔法、#小說\u{3000}#"),
        ["讀書", "rust", "筆記", "魔法", "小說"]
    );
    assert_eq!(split_tags("  , ，  "), Vec::<String>::new());
}

#[test]
fn quoted_text_is_one_tag_with_its_spaces() {
    assert_eq!(split_tags("讀書 \"to read\""), ["讀書", "to read"]);
    assert_eq!(split_tags("「待 讀」 \"a, b\""), ["待 讀", "a, b"]);
    assert_eq!(split_tags("\"#to read\""), ["to read"]);
    assert_eq!(split_tags("「他說\"好\"」"), ["他說\"好\""]);
}

#[test]
fn quotes_split_words_they_touch() {
    assert_eq!(split_tags("a\"b c\"d"), ["a", "b c", "d"]);
}

#[test]
fn an_unclosed_quote_runs_to_the_end() {
    assert_eq!(split_tags("讀書 \"to read"), ["讀書", "to read"]);
    assert_eq!(split_tags("「科幻 小說"), ["科幻 小說"]);
    assert_eq!(split_tags("\"  "), Vec::<String>::new());
}

#[test]
fn empty_quotes_add_nothing() {
    assert_eq!(split_tags("\"\" a 「」"), ["a"]);
}
