use std::path::Path;
use std::{fs, thread};

use voile_core::language::{Language, LanguageChoice};
use voile_core::preferences::HostError;

use super::settings::{About, Images, Notice};
use super::{Clauses, Details, List, Phrase, Quoted, apply, is_chinese, language, set_pseudo};

fn trusted() -> Notice {
    Notice::HostTrusted {
        host: "example.com".to_owned(),
    }
}

#[test]
fn stored_phrases_follow_the_language() {
    let own: Phrase = trusted().into();
    let core: Phrase = HostError::Invalid("a b".to_owned()).into();
    let nested: Phrase = Notice::SaveFailed {
        error: core.clone(),
    }
    .into();
    assert_eq!(
        nested.to_string(),
        "無法寫入偏好設定：「a b」不是有效的網域"
    );
    set_pseudo(true);
    for phrase in [&own, &core, &nested] {
        assert!(!phrase.to_string().contains(is_chinese), "{phrase}");
    }
    assert!(own.to_string().contains("example.com"));
    set_pseudo(false);
    assert!(own.to_string().starts_with("已信任 example.com"));
}

#[test]
fn phrases_with_the_same_text_are_equal() {
    let phrase = Phrase::from(trusted());
    assert_eq!(phrase, phrase.clone());
    assert_ne!(phrase, Phrase::from(Images::NoHosts));
}

#[test]
fn a_language_switch_in_one_test_does_not_reach_other_threads() {
    set_pseudo(true);
    let elsewhere = thread::spawn(|| About::Repository.to_string());
    assert_eq!(elsewhere.join().unwrap(), "原始碼：");
}

#[test]
fn choosing_a_language_applies_it() {
    for (choice, expected) in [
        (LanguageChoice::System, Language::TraditionalChinese),
        (LanguageChoice::Fixed(Language::English), Language::English),
        (
            LanguageChoice::Fixed(Language::Japanese),
            Language::Japanese,
        ),
        (
            LanguageChoice::Fixed(Language::TraditionalChinese),
            Language::TraditionalChinese,
        ),
    ] {
        apply(choice);
        assert_eq!(language(), expected);
    }
}

#[test]
fn stored_phrases_are_shown_in_the_chosen_language() {
    let phrase = Phrase::from(trusted());
    apply(LanguageChoice::Fixed(Language::English));
    assert!(phrase.to_string().starts_with("example.com is now trusted"));
    apply(LanguageChoice::Fixed(Language::Japanese));
    assert!(phrase.to_string().starts_with("example.com を信頼しました"));
}

#[test]
fn joined_texts_use_the_punctuation_of_the_language() {
    let names = || vec!["a".to_owned(), "b".to_owned()];
    let clauses = || Clauses(vec![Images::AddHost.into(), Images::RemoveHost.into()]);
    let shown = || {
        [
            List(names()).to_string(),
            Quoted(names()).to_string(),
            Details(names()).to_string(),
            clauses().to_string(),
        ]
    };
    assert_eq!(shown(), ["a、b", "「a」「b」", "a　b", "加入；移除"]);
    apply(LanguageChoice::Fixed(Language::English));
    assert_eq!(shown(), ["a, b", "\"a\", \"b\"", "a · b", "Add; Remove"]);
    apply(LanguageChoice::Fixed(Language::Japanese));
    assert_eq!(shown(), ["a、b", "「a」「b」", "a　b", "追加；削除"]);
}

#[test]
fn english_uses_straight_quotes() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/i18n");
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let source = fs::read_to_string(&path).unwrap();
        let curly = |c| matches!(c, '\u{2018}' | '\u{2019}' | '\u{201c}' | '\u{201d}');
        assert!(!source.contains(curly), "{}", path.display());
    }
}
