use iced::Color;
use iced::widget::button::Status;

use super::paint::paint;
use super::{DARK, Kind, LIGHT, Scheme, contrast, scheme, style, theme};

const THEME_JSON: &str = include_str!("../../assets/theme.json");
const TEXT: f32 = 4.5;
const BOUNDARY: f32 = 3.0;

fn hex(color: Color) -> String {
    let [r, g, b, _] = color.into_rgba8();
    format!("#{r:02X}{g:02X}{b:02X}")
}

fn manual(name: &str) -> serde_json::Value {
    let all: serde_json::Value = serde_json::from_str(THEME_JSON).expect("theme.json 可解析");
    all[name].clone()
}

fn assert_matches_manual(scheme: &Scheme, name: &str) {
    let manual = manual(name);
    let pairs = [
        ("windowBg", scheme.window),
        ("readingBg", scheme.reading),
        ("text", scheme.text),
        ("mutedText", scheme.muted),
        ("link", scheme.link),
        ("buttonBg", scheme.button),
        ("buttonText", scheme.button_text),
        ("border", scheme.border),
        ("selectionBg", scheme.selection),
        ("selectionText", scheme.selection_text),
        ("focus", scheme.focus),
    ];
    for (key, color) in pairs {
        let expected = manual[key].as_str().expect("色表有這個欄位");
        assert_eq!(hex(color), expected.to_uppercase(), "{name}.{key}");
    }
}

#[test]
fn theme_colors_come_from_the_brand_manual() {
    assert_matches_manual(&DARK, "dark");
    assert_matches_manual(&LIGHT, "light");
}

pub(crate) fn assert_contrast(foreground: Color, background: Color, minimum: f32, label: &str) {
    let ratio = contrast(foreground, background);
    assert!(
        ratio >= minimum,
        "{label}：{} 對 {} 只有 {ratio:.2}:1，至少要 {minimum}:1",
        hex(foreground),
        hex(background)
    );
}

#[test]
fn contrast_matches_the_published_ratios() {
    let ratio = contrast(DARK.text, DARK.window);
    assert!((ratio - 15.51).abs() < 0.01, "{ratio}");
    let ratio = contrast(LIGHT.border, LIGHT.window);
    assert!((ratio - 3.17).abs() < 0.01, "{ratio}");
}

#[test]
fn manual_contrast_table_holds_for_both_themes() {
    for scheme in [&DARK, &LIGHT] {
        let checks = [
            (scheme.text, scheme.window, TEXT, "主要文字／視窗"),
            (scheme.text, scheme.reading, TEXT, "主要文字／閱讀區"),
            (scheme.muted, scheme.window, TEXT, "次要文字／視窗"),
            (scheme.muted, scheme.reading, TEXT, "次要文字／閱讀區"),
            (scheme.link, scheme.window, TEXT, "連結／視窗"),
            (scheme.link, scheme.reading, TEXT, "連結／閱讀區"),
            (scheme.button_text, scheme.button, TEXT, "按鈕文字／按鈕底"),
            (
                scheme.selection_text,
                scheme.selection,
                TEXT,
                "選取文字／選取底",
            ),
            (scheme.border, scheme.window, BOUNDARY, "邊框／視窗"),
            (scheme.border, scheme.reading, BOUNDARY, "邊框／閱讀區"),
            (scheme.focus, scheme.window, BOUNDARY, "焦點／視窗"),
            (scheme.focus, scheme.reading, BOUNDARY, "焦點／閱讀區"),
            (scheme.focus, scheme.selection, BOUNDARY, "焦點／選取底"),
        ];
        for (foreground, background, minimum, label) in checks {
            assert_contrast(foreground, background, minimum, label);
        }
    }
}

#[test]
fn colors_added_outside_the_manual_stay_readable() {
    for scheme in [&DARK, &LIGHT] {
        assert_contrast(scheme.danger, scheme.window, TEXT, "錯誤文字／視窗");
        assert_contrast(scheme.danger, scheme.reading, TEXT, "錯誤文字／閱讀區");
    }
}

#[test]
fn the_ai_mark_stays_readable_on_every_background_it_can_sit_on() {
    for dark in [false, true] {
        let theme = theme(dark);
        let scheme = scheme(&theme);
        let mark = style::mark(&theme);
        let label = mark.text_color.expect("標籤有自己的文字色");
        assert_eq!(mark.background, None);
        let rows = [Kind::Text, Kind::SelectedRow].map(|kind| {
            [Status::Active, Status::Hovered, Status::Pressed]
                .map(|status| paint(dark, kind, status).background)
        });
        let rows = rows.into_iter().flatten().flatten();
        for background in rows.chain([scheme.window, scheme.reading, scheme.selection]) {
            assert_contrast(label, background, TEXT, "AI 標籤的文字");
            assert_contrast(mark.border.color, background, BOUNDARY, "AI 標籤的外框");
        }
    }
}

#[test]
fn themes_report_their_own_scheme() {
    assert_eq!(scheme(&theme(true)), &DARK);
    assert_eq!(scheme(&theme(false)), &LIGHT);
    assert_eq!(theme(true).palette().background, DARK.window);
    assert_eq!(
        theme(false).extended_palette().primary.base.color,
        LIGHT.button
    );
}
