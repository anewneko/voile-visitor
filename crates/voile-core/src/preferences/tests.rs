use std::fs;
use std::path::PathBuf;

use super::{
    HostError, PreferenceError, PreferenceStore, Preferences, RemoteImages, host_of, normalize_host,
};
use crate::language::{Language, LanguageChoice};

fn temp_file(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("voile-preferences-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir.join("preferences.json")
}

#[test]
fn the_language_is_kept_and_unknown_languages_do_not_reset_the_file() {
    let file = temp_file("language");
    let store = PreferenceStore::new(file.clone());
    let mut preferences = Preferences::default();
    assert_eq!(preferences.language, LanguageChoice::System);
    preferences.language = LanguageChoice::Fixed(Language::TraditionalChinese);
    store.save(&preferences).unwrap();
    assert_eq!(store.load().unwrap(), preferences);
    let newer = r#"{"version": 1, "trusted_hosts": ["example.com"], "language": "tlh"}"#;
    fs::write(&file, newer).unwrap();
    let read = store.load().unwrap();
    assert_eq!(read.language, LanguageChoice::System);
    assert_eq!(read.trusted_hosts, ["example.com"]);
}

#[test]
fn host_of_drops_scheme_credentials_port_and_path() {
    assert_eq!(
        host_of("https://user:pw@Img.Example.COM:8443/a/b.png?x#y").as_deref(),
        Some("img.example.com")
    );
    assert_eq!(
        host_of("http://example.com.").as_deref(),
        Some("example.com")
    );
    assert_eq!(host_of("http://[::1]:8080/x").as_deref(), Some("[::1]"));
    assert_eq!(host_of("example.com/a.png"), None);
    assert_eq!(host_of("https:///a.png"), None);
}

#[test]
fn normalize_host_accepts_domains_and_whole_urls() {
    let ok = |input: &str| normalize_host(input).unwrap();
    assert_eq!(ok("  Example.com "), "example.com");
    assert_eq!(ok("https://cdn.example.com/x.png"), "cdn.example.com");
    assert_eq!(ok("*.example.com"), "example.com");
    assert_eq!(ok(".example.com"), "example.com");
    assert_eq!(ok("example.com:443/path"), "example.com");
    assert_eq!(ok("圖片.例子.台灣"), "圖片.例子.台灣");
    assert_eq!(ok("[::1]"), "[::1]");
}

#[test]
fn normalize_host_rejects_empty_and_malformed_input() {
    assert_eq!(normalize_host("   "), Err(HostError::Empty));
    assert_eq!(normalize_host("https://"), Err(HostError::Empty));
    assert!(matches!(
        normalize_host("a b.com"),
        Err(HostError::Invalid(_))
    ));
    assert!(matches!(
        normalize_host("a..com"),
        Err(HostError::Invalid(_))
    ));
    assert!(matches!(
        normalize_host("-a.com"),
        Err(HostError::Invalid(_))
    ));
    assert!(matches!(
        normalize_host("a!.com"),
        Err(HostError::Invalid(_))
    ));
}

#[test]
fn trusted_domains_cover_their_subdomains_only() {
    let mut preferences = Preferences::default();
    assert_eq!(
        preferences.trust("https://Example.com/a.png"),
        Ok("example.com".to_owned())
    );
    assert!(preferences.trusts("https://example.com/a.png"));
    assert!(preferences.trusts("https://img.cdn.example.com/a.png"));
    assert!(!preferences.trusts("https://badexample.com/a.png"));
    assert!(!preferences.trusts("https://example.com.evil.net/a.png"));
    assert!(!preferences.trusts("not a url"));
}

#[test]
fn trusting_keeps_the_list_sorted_without_duplicates() {
    let mut preferences = Preferences::default();
    for host in ["b.com", "a.com", "B.com", "c.com"] {
        preferences.trust(host).unwrap();
    }
    assert_eq!(preferences.trusted_hosts, ["a.com", "b.com", "c.com"]);
    assert!(preferences.distrust("b.com"));
    assert!(!preferences.distrust("b.com"));
    assert_eq!(preferences.trusted_hosts, ["a.com", "c.com"]);
}

#[test]
fn always_loading_allows_every_web_image() {
    let mut preferences = Preferences::default();
    assert!(!preferences.allows_image("https://a.com/x.png"));
    preferences.trust("a.com").unwrap();
    assert!(preferences.allows_image("https://a.com/x.png"));
    assert!(!preferences.allows_image("https://b.com/x.png"));
    preferences.remote_images = RemoteImages::Always;
    assert!(preferences.allows_image("https://b.com/x.png"));
}

#[test]
fn store_round_trips_and_missing_file_is_default() {
    let file = temp_file("round");
    let store = PreferenceStore::new(file.clone());
    assert_eq!(store.load().unwrap(), Preferences::default());
    let mut preferences = Preferences {
        remote_images: RemoteImages::Always,
        ..Preferences::default()
    };
    preferences.trust("example.com").unwrap();
    store.save(&preferences).unwrap();
    assert_eq!(store.load().unwrap(), preferences);
    let written = fs::read_to_string(&file).unwrap();
    assert!(written.contains("\"version\": 1"), "{written}");
    assert!(
        written.contains("\"remote_images\": \"always\""),
        "{written}"
    );
    let _ = fs::remove_dir_all(file.parent().unwrap());
}

#[test]
fn loading_tidies_hand_edited_host_lists() {
    let file = temp_file("tidy");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(
        &file,
        r#"{"version":1,"trusted_hosts":["B.com","a.com","not valid","b.com"],"future":1}"#,
    )
    .unwrap();
    let preferences = PreferenceStore::new(file.clone()).load().unwrap();
    assert_eq!(preferences.remote_images, RemoteImages::Ask);
    assert_eq!(preferences.trusted_hosts, ["a.com", "b.com"]);
    let _ = fs::remove_dir_all(file.parent().unwrap());
}

#[test]
fn corrupt_and_newer_files_are_errors_and_can_be_set_aside() {
    let file = temp_file("bad");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let store = PreferenceStore::new(file.clone());
    fs::write(&file, r#"{"version":2}"#).unwrap();
    assert!(matches!(
        store.load(),
        Err(PreferenceError::UnknownVersion { version: 2, .. })
    ));
    fs::write(&file, "{ broken").unwrap();
    assert!(matches!(store.load(), Err(PreferenceError::Corrupt { .. })));
    let aside = store.set_aside().unwrap();
    assert!(aside.ends_with("preferences.json.bad"));
    assert_eq!(store.load().unwrap(), Preferences::default());
    let _ = fs::remove_dir_all(file.parent().unwrap());
}
