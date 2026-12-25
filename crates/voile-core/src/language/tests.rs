use std::io;

use super::{Language, LanguageChoice, Localized, PathFault, Reason};
use crate::preferences::HostError;

#[test]
fn every_chinese_system_uses_traditional_chinese() {
    for locale in [
        "zh-TW",
        "zh-Hant-HK",
        "zh-CN",
        "zh_CN.UTF-8",
        "ZH",
        "zh-Hans",
    ] {
        assert_eq!(
            Language::for_system(Some(locale)),
            Language::TraditionalChinese,
            "{locale}"
        );
    }
}

#[test]
fn english_and_japanese_systems_use_their_own_language() {
    for locale in ["en-US", "en-GB", "en", "en_US.UTF-8"] {
        assert_eq!(
            Language::for_system(Some(locale)),
            Language::English,
            "{locale}"
        );
    }
    for locale in ["ja-JP", "ja", "JA_jp"] {
        assert_eq!(
            Language::for_system(Some(locale)),
            Language::Japanese,
            "{locale}"
        );
    }
}

#[test]
fn unsupported_or_unknown_systems_use_english() {
    for locale in [Some("fr-FR"), Some("ko-KR"), Some("zhx-XX"), Some(""), None] {
        assert_eq!(
            Language::for_system(locale),
            Language::English,
            "{locale:?}"
        );
    }
}

#[test]
fn every_supported_language_is_found_by_its_code_and_by_the_system() {
    for language in Language::ALL {
        assert_eq!(Language::from_code(language.code()), Some(language));
        assert_eq!(Language::for_system(Some(language.code())), language);
        assert_eq!(
            LanguageChoice::Fixed(language).resolve(Some("fr")),
            language
        );
    }
    assert_eq!(Language::from_code("zh"), None);
}

#[test]
fn choices_are_stored_as_codes_and_unknown_codes_follow_the_system() {
    let stored = |choice| serde_json::to_string(&choice).unwrap();
    assert_eq!(stored(LanguageChoice::System), "\"system\"");
    let fixed = LanguageChoice::Fixed(Language::TraditionalChinese);
    assert_eq!(stored(fixed), "\"zh-TW\"");
    let read = |text: &str| serde_json::from_str::<LanguageChoice>(text).unwrap();
    assert_eq!(read("\"zh-TW\""), fixed);
    for language in Language::ALL {
        let choice = LanguageChoice::Fixed(language);
        assert_eq!(read(&stored(choice)), choice);
    }
    for unknown in ["\"system\"", "\"tlh\"", "\"\""] {
        assert_eq!(read(unknown), LanguageChoice::System);
    }
}

#[test]
fn reasons_keep_the_error_and_compare_by_text() {
    let invalid = |host: &str| Reason::new(HostError::Invalid(host.to_owned()));
    let kept = invalid("a b");
    assert_eq!(kept.to_string(), "「a b」不是有效的網域");
    assert_eq!(
        kept.localized(Language::TraditionalChinese),
        kept.to_string()
    );
    assert_eq!(kept.clone(), kept);
    assert_ne!(kept, invalid("c d"));
}

#[test]
fn path_faults_inside_io_errors_can_still_change_language() {
    let error = io::Error::from(PathFault::NotAFolder);
    assert_eq!(error.kind(), io::ErrorKind::NotADirectory);
    assert_eq!(error.to_string(), "不是資料夾");
    let inner = error.get_ref().unwrap();
    assert_eq!(inner.downcast_ref(), Some(&PathFault::NotAFolder));
    let system = io::Error::from_raw_os_error(2);
    assert_eq!(
        system.localized(Language::TraditionalChinese),
        system.to_string()
    );
}
