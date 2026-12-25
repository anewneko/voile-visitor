use iced::advanced::graphics::text::font_system;
use iced::advanced::renderer::{self, Headless};
use iced::widget::{column, text};
use iced::{Color, Element, Font, Pixels, Size, Theme, mouse};
use iced_test::futures::futures::executor::block_on;
use iced_test::runtime::user_interface::{Cache, UserInterface};
use voile_core::language::{Language, LanguageChoice};

use crate::i18n;
use crate::render::{
    document_font, follow_language, heading_font, load_fonts, ui_bold_font, ui_font,
};

const LINE: f32 = 40.0;
const WINDOW: Size<u32> = Size::new(400, 80);

fn sample() -> Element<'static, ()> {
    let sample = "設定を読み込む。「ABC」 Text";
    column![
        text(sample).height(LINE),
        text(sample).font(document_font()).height(LINE)
    ]
    .into()
}

fn faces() -> usize {
    font_system().write().unwrap().raw().db().len()
}

#[test]
fn text_already_on_screen_follows_the_language_but_documents_do_not() {
    assert!(load_fonts());
    let mut renderer = block_on(<iced::Renderer as Headless>::new(
        Font::DEFAULT,
        Pixels(16.0),
        None,
    ))
    .expect("可建立無視窗渲染器");
    let mut cache = Cache::default();
    let mut lines = |language| {
        follow_language(language);
        let mut ui: UserInterface<'_, (), Theme, iced::Renderer> = UserInterface::build(
            sample(),
            Size::new(400.0, 80.0),
            std::mem::take(&mut cache),
            &mut renderer,
        );
        let style = renderer::Style {
            text_color: Color::BLACK,
        };
        ui.draw(
            &mut renderer,
            &Theme::Light,
            &style,
            mouse::Cursor::Unavailable,
        );
        cache = ui.into_cache();
        let mut pixels = renderer.screenshot(WINDOW, 1.0, Color::WHITE);
        let document = pixels.split_off(pixels.len() / 2);
        (pixels, document)
    };
    let (chinese, document) = lines(Language::TraditionalChinese);
    let (japanese, still_document) = lines(Language::Japanese);
    let loaded = faces();
    let (english, _) = lines(Language::English);
    let (again, _) = lines(Language::Japanese);
    assert!(chinese == document, "中文介面和文件用同一個字型");
    assert!(japanese != chinese, "切換後要換成日文字型");
    assert!(still_document == document, "文件內容的字型不變");
    assert!(english == chinese);
    assert!(again == japanese);
    assert_eq!(faces(), loaded, "重新排版不會多載入字型");
}

#[test]
fn only_japanese_uses_the_japanese_fonts() {
    let families = || [ui_font(), ui_bold_font(), heading_font(), document_font()];
    let chinese = families();
    i18n::apply(LanguageChoice::Fixed(Language::English));
    assert_eq!(families(), chinese);
    i18n::apply(LanguageChoice::Fixed(Language::Japanese));
    let japanese = families();
    for (font, name) in japanese.iter().zip([
        "Noto Sans JP",
        "Noto Sans JP",
        "Noto Serif JP",
        "Noto Sans TC",
    ]) {
        assert_eq!(font.family, iced::font::Family::Name(name));
    }
    assert_eq!(
        japanese.map(|font| font.weight),
        chinese.map(|font| font.weight)
    );
}
