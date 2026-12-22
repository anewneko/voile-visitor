use crate::render::highlight::RULES;
use crate::render::view::style::Colors;
use crate::theme::tests::assert_contrast;
use crate::theme::{self, DARK, LIGHT};

const TEXT: f32 = 4.5;

#[test]
fn accent_and_link_colors_are_readable_on_the_reading_area() {
    for scheme in [&DARK, &LIGHT] {
        let colors = Colors::from_theme(&theme::theme(scheme.dark));
        let reading = scheme.reading;
        assert_contrast(colors.emphasis, reading, TEXT, "強調色／閱讀區");
        assert_contrast(colors.broken, reading, TEXT, "斷鏈／閱讀區");
        assert_contrast(colors.faded, reading, TEXT, "淡色／閱讀區");
        assert_contrast(
            colors.text,
            colors.code_background,
            TEXT,
            "程式碼文字／程式碼底",
        );
        assert_ne!(colors.emphasis, colors.link);
        assert_ne!(colors.broken, colors.link);
    }
}

#[test]
fn text_stays_readable_over_selection_and_search_marks() {
    for scheme in [&DARK, &LIGHT] {
        let colors = Colors::from_theme(&theme::theme(scheme.dark));
        for (background, label) in [
            (colors.selection, "選取"),
            (colors.mark, "命中"),
            (colors.mark_current, "目前命中"),
        ] {
            assert_contrast(colors.text, background, TEXT, label);
            assert_contrast(colors.link, background, TEXT, label);
        }
    }
}

#[test]
fn code_highlight_colors_are_readable_on_code_and_reading_backgrounds() {
    for scheme in [&DARK, &LIGHT] {
        let colors = Colors::from_theme(&theme::theme(scheme.dark));
        for rule in &RULES {
            let color = if scheme.dark { rule.dark } else { rule.light };
            assert_contrast(color, colors.code_background, TEXT, rule.scopes);
            assert_contrast(color, scheme.reading, TEXT, rule.scopes);
        }
    }
}
