use std::fs;

use iced_test::simulator::Simulator;
use voile_core::preferences::{PreferenceStore, Preferences, RemoteImages};

use super::harness::{Files, Harness};
use super::icons::click_icon;
use super::search::settings;
use crate::browser::settings::{CacheSize, REPOSITORY_ID, Section, SettingsMessage};
use crate::browser::{Browser, Message};
use crate::images::{DiskCache, sample_png};
use crate::render::Picture;
use crate::theme::Icon;

const WINDOW: (f32, f32) = (1000.0, 700.0);
const REMOTE: &str = "http://127.0.0.1:1/x.png";
const OTHER: &str = "http://localhost:1/y.png";

fn clicked(browser: &Browser, label: &str) -> Vec<Message> {
    let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
    let _ = ui
        .click(label)
        .unwrap_or_else(|_| panic!("找得到「{label}」"));
    ui.into_messages().collect()
}

fn setting(message: SettingsMessage) -> Message {
    Message::Settings(message)
}

fn with_images(files: &Files, source: &str) -> Harness {
    let path = files.write("a.md", source);
    let mut harness = Harness::new(&[]);
    harness.browser.images.cache = Some(DiskCache::new(files.path("image-cache")));
    harness.browser.preference_store = Some(PreferenceStore::new(files.path("preferences.json")));
    harness.send(Message::FilesChosen(vec![path]));
    harness
}

fn picture(harness: &Harness, src: &str) -> Option<Picture> {
    harness.loaded().page.picture(src).cloned()
}

fn saved(files: &Files) -> Preferences {
    PreferenceStore::new(files.path("preferences.json"))
        .load()
        .expect("讀得到偏好設定")
}

#[test]
fn appearance_switches_the_theme_and_the_zoom() {
    let files = Files::new();
    let path = files.write("a.md", "# 甲\n");
    let mut harness = Harness::new(&[path]);
    harness.send(setting(SettingsMessage::Open(Section::Appearance)));
    let light = clicked(&harness.browser, "淺色");
    assert_eq!(light, [setting(SettingsMessage::Dark(false))]);
    harness.send(setting(SettingsMessage::Dark(false)));
    assert!(!harness.browser.dark);
    let dark = clicked(&harness.browser, "深色");
    assert_eq!(dark, [setting(SettingsMessage::Dark(true))]);
    harness.send(setting(SettingsMessage::Dark(true)));
    assert!(harness.browser.dark);
    assert!(harness.loaded().page.is_dark());
    assert_eq!(clicked(&harness.browser, "回到 100%"), []);
    let larger = click_icon(&harness.browser, Icon::Plus);
    assert_eq!(larger.len(), 1);
    for message in larger {
        harness.send(message);
    }
    assert_eq!(harness.browser.zoom_level().percent(), 110);
    assert!(harness.browser.dialog.is_some());
}

#[test]
fn the_about_page_opens_the_repository_without_any_document() {
    let mut harness = Harness::new(&[]);
    harness.send(setting(SettingsMessage::Open(Section::About)));
    let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
    let _ = ui
        .click(iced_test::selector::id(REPOSITORY_ID))
        .expect("找得到原始碼的網址");
    let messages: Vec<Message> = ui.into_messages().collect();
    assert_eq!(messages, [setting(SettingsMessage::OpenRepository)]);
    for message in messages {
        drop(harness.browser.update(message));
    }
    assert!(
        harness
            .status()
            .contains("https://github.com/anewneko/voile-visitor")
    );
}

#[test]
fn always_loading_and_trusted_domains_skip_the_click() {
    let files = Files::new();
    let mut harness = with_images(&files, &format!("![甲]({REMOTE})\n\n![乙]({OTHER})\n"));
    assert_eq!(picture(&harness, REMOTE), Some(Picture::Blocked));
    harness.send(setting(SettingsMessage::Open(Section::Images)));
    harness.send(setting(SettingsMessage::HostChanged(
        "https://127.0.0.1/whatever".to_owned(),
    )));
    harness.send(setting(SettingsMessage::AddHost));
    assert_eq!(harness.browser.preferences.trusted_hosts, ["127.0.0.1"]);
    assert!(matches!(
        picture(&harness, REMOTE),
        Some(Picture::Failed(_))
    ));
    assert_eq!(picture(&harness, OTHER), Some(Picture::Blocked));
    assert_eq!(saved(&files).trusted_hosts, ["127.0.0.1"]);
    harness.send(setting(SettingsMessage::RemoteImages(RemoteImages::Always)));
    assert!(matches!(picture(&harness, OTHER), Some(Picture::Failed(_))));
    assert_eq!(saved(&files).remote_images, RemoteImages::Always);
    harness.send(setting(SettingsMessage::RemoveHost("127.0.0.1".to_owned())));
    assert_eq!(saved(&files).trusted_hosts, Vec::<String>::new());
}

#[test]
fn invalid_domains_stay_in_the_box_with_a_reason() {
    let files = Files::new();
    let mut harness = with_images(&files, "沒有圖片\n");
    harness.send(setting(SettingsMessage::Open(Section::Images)));
    harness.send(setting(SettingsMessage::HostChanged("a b.com".to_owned())));
    harness.send(setting(SettingsMessage::AddHost));
    let state = harness.browser.settings_state().expect("設定開著");
    assert_eq!(state.host, "a b.com");
    assert!(
        state
            .host_error
            .as_ref()
            .is_some_and(|error| error.to_string().contains("a b.com"))
    );
    assert_eq!(
        harness.browser.preferences.trusted_hosts,
        Vec::<String>::new()
    );
}

#[test]
fn the_image_bar_offers_to_trust_a_single_domain() {
    let files = Files::new();
    let mut harness = with_images(&files, &format!("![甲]({REMOTE})\n"));
    let trust = setting(SettingsMessage::TrustHost("127.0.0.1".to_owned()));
    assert_eq!(
        clicked(&harness.browser, "一律信任這個網域"),
        std::slice::from_ref(&trust)
    );
    harness.send(trust);
    assert!(matches!(
        picture(&harness, REMOTE),
        Some(Picture::Failed(_))
    ));
    assert!(harness.browser.image_bar().is_none());
    assert_eq!(saved(&files).trusted_hosts, ["127.0.0.1"]);
    let two = with_images(&files, &format!("![甲]({REMOTE})\n\n![乙]({OTHER})\n"));
    let mut ui = Simulator::with_size(settings(), WINDOW, two.browser.view());
    assert!(ui.find("載入網路圖片").is_ok());
    assert!(ui.find("一律信任這個網域").is_err());
}

#[test]
fn the_cache_size_is_measured_and_can_be_cleared() {
    let files = Files::new();
    let mut harness = with_images(&files, "沒有圖片\n");
    let cache = DiskCache::new(files.path("image-cache"));
    cache.write("https://a.example/x.png", &sample_png(4, 4));
    harness.send(setting(SettingsMessage::Open(Section::Images)));
    let state = harness.browser.settings_state().expect("設定開著");
    assert!(matches!(state.cache, CacheSize::Known(size) if size > 0));
    harness.send(setting(SettingsMessage::ClearCache));
    let state = harness.browser.settings_state().expect("設定開著");
    assert_eq!(state.cache, CacheSize::Known(0));
    assert!(cache.read("https://a.example/x.png").is_none());
    assert_eq!(harness.status(), "已清除圖片快取");
}

#[test]
fn preferences_come_back_and_bad_files_are_set_aside() {
    let files = Files::new();
    let file = files.path("config/preferences.json");
    let mut first = Harness::new(&[]);
    first
        .browser
        .open_preferences(PreferenceStore::new(file.clone()));
    first.send(setting(SettingsMessage::TrustHost(
        "example.com".to_owned(),
    )));
    let mut second = Harness::new(&[]);
    second
        .browser
        .open_preferences(PreferenceStore::new(file.clone()));
    assert_eq!(second.browser.preferences.trusted_hosts, ["example.com"]);
    fs::write(&file, "{ broken").unwrap();
    let mut third = Harness::new(&[]);
    third
        .browser
        .open_preferences(PreferenceStore::new(file.clone()));
    assert_eq!(third.browser.preferences, Preferences::default());
    assert!(third.status().contains("已損毀"), "{}", third.status());
    assert!(files.path("config/preferences.json.bad").exists());
}

#[test]
fn an_old_session_file_still_brings_back_the_dark_theme() {
    let files = Files::new();
    let session = files.path("config/session.json");
    fs::create_dir_all(session.parent().unwrap()).unwrap();
    fs::write(&session, br#"{"version": 1, "tabs": [], "dark": true}"#).unwrap();
    let harness = Harness::with_stores(&[], &files.path("config/drafts"), Some(&session));
    assert!(harness.browser.dark);
}
