use iced::advanced::widget::Operation;
use iced::widget::Id;
use iced::{Element, Pixels, Rectangle, Size};
use iced_test::core::renderer::Headless;
use iced_test::futures::futures::executor::block_on;
use iced_test::runtime::user_interface::{Cache, UserInterface};
use voile_core::language::{Language, LanguageChoice};
use voile_core::preferences::PreferenceStore;

use super::harness::{Files, Harness};
use crate::browser::settings::{CacheSize, Section, SettingsMessage};
use crate::browser::{JAPANESE_NAME, Message};
use crate::i18n::{is_chinese, native_name, set_pseudo};
use crate::render::DEFAULT_FONT;

const TALL: Size = Size::new(1000.0, 4000.0);

#[derive(Default)]
struct Texts(Vec<String>);

impl Operation for Texts {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn text(&mut self, _id: Option<&Id>, _bounds: Rectangle, text: &str) {
        self.0.push(text.to_owned());
    }
}

pub(super) fn texts<M>(view: Element<'_, M>) -> Vec<String> {
    let mut renderer = block_on(iced::Renderer::new(DEFAULT_FONT, Pixels(16.0), None))
        .expect("可建立無視窗渲染器");
    let mut ui = UserInterface::build(view, TALL, Cache::new(), &mut renderer);
    let mut texts = Texts::default();
    ui.operate(&renderer, &mut texts);
    texts.0
}

pub(super) fn assert_translated<M>(what: &str, view: Element<'_, M>) {
    assert_eq!(leftovers(view), Vec::<String>::new(), "{what}");
}

pub(super) fn leftovers<M>(view: Element<'_, M>) -> Vec<String> {
    let names = Language::ALL.map(native_name);
    texts(view)
        .into_iter()
        .filter(|text| text.contains(is_chinese))
        .filter(|text| text != JAPANESE_NAME && !names.contains(&text.as_str()))
        .collect()
}

fn setting(message: SettingsMessage) -> Message {
    Message::Settings(message)
}

#[test]
fn the_settings_dialog_changes_language_while_it_is_open() {
    let mut harness = Harness::new(&[]);
    harness.send(setting(SettingsMessage::Open(Section::Images)));
    harness.send(setting(SettingsMessage::HostChanged("a b".to_owned())));
    harness.send(setting(SettingsMessage::AddHost));
    let before = texts(harness.browser.dialog_view().expect("設定開著"));
    assert!(before.contains(&"「a b」不是有效的網域".to_owned()));
    set_pseudo(true);
    for section in Section::ALL {
        harness.send(setting(SettingsMessage::Show(section)));
        let view = harness.browser.dialog_view().expect("設定開著");
        assert_eq!(leftovers(view), Vec::<String>::new(), "{section:?}");
    }
    harness.send(setting(SettingsMessage::Show(Section::Images)));
    for cache in [
        CacheSize::Unavailable,
        CacheSize::Measuring,
        CacheSize::Clearing,
        CacheSize::Known(1),
    ] {
        let mut settings = harness.browser.settings_state().expect("設定開著").clone();
        settings.cache = cache;
        let view = harness.browser.settings_view(&settings);
        assert_eq!(leftovers(view), Vec::<String>::new());
    }
}

#[test]
fn a_message_in_the_status_bar_changes_language_too() {
    let mut harness = Harness::new(&[]);
    harness.send(setting(SettingsMessage::CacheCleared(0)));
    assert_eq!(harness.status(), "已清除圖片快取");
    set_pseudo(true);
    assert!(!harness.status().contains(is_chinese));
}

#[test]
fn the_language_choice_is_offered_and_kept() {
    let files = Files::new();
    let store = PreferenceStore::new(files.path("config/preferences.json"));
    let mut harness = Harness::new(&[]);
    harness.browser.open_preferences(store.clone());
    harness.send(setting(SettingsMessage::Open(Section::Appearance)));
    let shown = texts(harness.browser.dialog_view().expect("設定開著"));
    for label in ["語言", "跟隨系統", "繁體中文"] {
        assert!(shown.contains(&label.to_owned()), "{shown:?}");
    }
    assert_eq!(harness.browser.preferences.language, LanguageChoice::System);
    let fixed = LanguageChoice::Fixed(Language::TraditionalChinese);
    harness.send(setting(SettingsMessage::Language(fixed)));
    assert_eq!(store.load().unwrap().language, fixed);
    let mut reopened = Harness::new(&[]);
    reopened.browser.open_preferences(store);
    assert_eq!(reopened.browser.preferences.language, fixed);
}
