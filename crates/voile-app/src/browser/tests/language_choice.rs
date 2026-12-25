use iced::Element;
use voile_core::language::{Language, LanguageChoice};

use super::harness::Harness;
use super::language::{leftovers, texts};
use crate::browser::Message;
use crate::browser::menu::MenuMessage;
use crate::browser::settings::{Section, SettingsMessage};
use crate::i18n::is_chinese;

const SAME_IN_JAPANESE: [&str; 3] = ["設定", "／", "繁體中文"];

fn choose(harness: &mut Harness, language: Language) {
    let choice = LanguageChoice::Fixed(language);
    harness.send(Message::Settings(SettingsMessage::Language(choice)));
}

fn section(harness: &Harness) -> Element<'_, Message> {
    harness.browser.dialog_view().expect("設定開著")
}

#[test]
fn settings_are_fully_translated() {
    let mut harness = Harness::new(&[]);
    for shown in Section::ALL {
        harness.send(Message::Settings(SettingsMessage::Open(shown)));
        choose(&mut harness, Language::TraditionalChinese);
        let chinese = texts(section(&harness));
        choose(&mut harness, Language::English);
        assert_eq!(
            leftovers(section(&harness)),
            Vec::<String>::new(),
            "{shown:?}"
        );
        choose(&mut harness, Language::Japanese);
        let same: Vec<String> = texts(section(&harness))
            .into_iter()
            .filter(|text| text.contains(is_chinese) && chinese.contains(text))
            .filter(|text| !SAME_IN_JAPANESE.contains(&text.as_str()))
            .filter(|text| text != crate::browser::JAPANESE_NAME && text != "日本語")
            .collect();
        assert_eq!(same, Vec::<String>::new(), "{shown:?}");
    }
}

#[test]
fn choosing_a_language_changes_the_open_window_at_once() {
    let mut harness = Harness::new(&[]);
    harness.send(Message::Settings(SettingsMessage::CacheCleared(0)));
    harness.send(Message::Menu(MenuMessage::Open));
    for (language, expected, status) in [
        (
            Language::English,
            [
                "Browse Markdown the way you browse a library.",
                "Open file…",
                "About Voile Visitor (F1)",
                "Reading history",
            ],
            "The image cache was cleared",
        ),
        (
            Language::Japanese,
            [
                "書庫をめぐるように、Markdown を閲覧する。",
                "ファイルを開く…",
                "Voile Visitor について（F1）",
                "閲覧履歴",
            ],
            "画像キャッシュを消去しました",
        ),
        (
            Language::TraditionalChinese,
            [
                "像逛書庫一樣，瀏覽 Markdown。",
                "開啟檔案…",
                "關於 Voile Visitor（F1）",
                "閱讀紀錄",
            ],
            "已清除圖片快取",
        ),
    ] {
        choose(&mut harness, language);
        let shown = texts(harness.browser.view());
        for text in expected {
            assert!(shown.contains(&text.to_owned()), "{text}：{shown:?}");
        }
        assert_eq!(harness.status(), status);
    }
}
