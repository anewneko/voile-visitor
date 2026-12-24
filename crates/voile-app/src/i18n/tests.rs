use std::thread;

use voile_core::language::{Language, LanguageChoice};
use voile_core::preferences::HostError;

use super::settings::{About, Images, Notice};
use super::{Phrase, apply, is_chinese, language, set_pseudo};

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
fn pending_text_does_not_change_so_leftovers_show_up() {
    set_pseudo(true);
    assert_eq!(Phrase::pending("還沒改").to_string(), "還沒改");
}

#[test]
fn a_language_switch_in_one_test_does_not_reach_other_threads() {
    set_pseudo(true);
    let elsewhere = thread::spawn(|| About::Repository.to_string());
    assert_eq!(elsewhere.join().unwrap(), "原始碼：");
}

#[test]
fn choosing_a_language_applies_it() {
    for choice in [
        LanguageChoice::System,
        LanguageChoice::Fixed(Language::TraditionalChinese),
    ] {
        apply(choice);
        assert_eq!(language(), Language::TraditionalChinese);
    }
}
