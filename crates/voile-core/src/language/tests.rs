use super::{Language, LanguageChoice};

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
fn unsupported_or_unknown_systems_use_the_fallback() {
    for locale in [Some("fr-FR"), Some("zhx-XX"), Some(""), None] {
        assert_eq!(Language::for_system(locale), Language::FALLBACK);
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
    for unknown in ["\"system\"", "\"tlh\"", "\"\""] {
        assert_eq!(read(unknown), LanguageChoice::System);
    }
}
