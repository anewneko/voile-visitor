use iced::Color;
use iced::widget::button::Status;
use serde_json::Value;

use super::button::{IconShape, Shape};
use super::contrast::contrast;
use super::icon::{ICON_SIZE, Icon};
use super::paint::{DISABLED_ALPHA, Kind, Paint, paint};
use super::segments;
use super::{DARK, LIGHT};

const SPEC: &str = include_str!("../../assets/buttons.json");
const STATES: [(&str, Status); 4] = [
    ("active", Status::Active),
    ("hovered", Status::Hovered),
    ("pressed", Status::Pressed),
    ("disabled", Status::Disabled),
];

fn spec() -> Value {
    serde_json::from_str(SPEC).expect("buttons.json 可解析")
}

fn numbers(value: &Value) -> Vec<f32> {
    let one = |value: &Value| {
        let number = value.as_f64().expect("數字");
        format!("{number}").parse::<f32>().expect("數字")
    };
    value
        .as_array()
        .map_or_else(|| vec![one(value)], |list| list.iter().map(one).collect())
}

fn color(value: &Value) -> Option<Color> {
    let hex = value.as_str()?.trim_start_matches('#');
    let byte = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).expect("色碼");
    let alpha = if hex.len() == 8 { byte(6) } else { 255 };
    Some(Color::from_rgba8(
        byte(0),
        byte(2),
        byte(4),
        f32::from(alpha) / 255.0,
    ))
}

fn assert_same(actual: Option<Color>, expected: Option<Color>, what: &str) {
    let parts = |color: Option<Color>| color.map(|color| [color.r, color.g, color.b, color.a]);
    match (parts(actual), parts(expected)) {
        (None, None) => {}
        (Some(actual), Some(expected)) => {
            for (left, right) in actual.into_iter().zip(expected) {
                assert!((left - right).abs() < 0.003, "{what}：{actual:?}");
            }
        }
        _ => panic!("{what}：{actual:?} 與 {expected:?}"),
    }
}

#[test]
fn sizes_match_the_button_spec() {
    let spec = spec();
    for (group, name, shape) in [
        ("sizes", "large", Shape::Large),
        ("sizes", "medium", Shape::Medium),
        ("sizes", "small", Shape::Small),
        ("rows", "menu", Shape::Menu),
        ("rows", "tree", Shape::Tree),
        ("rows", "settings", Shape::Nav),
        ("", "chip", Shape::Chip),
    ] {
        let expected = if group.is_empty() {
            &spec[name]
        } else {
            &spec[group][name]
        };
        let metrics = shape.metrics();
        assert_eq!(numbers(&expected["padding"]), metrics.padding, "{name}");
        assert_eq!(numbers(&expected["fontSize"]), [metrics.size], "{name}");
        assert_eq!(numbers(&expected["lineHeight"]), [metrics.line], "{name}");
        assert_eq!(numbers(&expected["gap"]), [metrics.gap], "{name}");
        assert_eq!(numbers(&expected["radius"]), metrics.radius, "{name}");
        let height = metrics.line + 2.0 * metrics.padding[0];
        assert_eq!(numbers(&expected["height"]), [height], "{name}");
    }
    for (name, shape) in [
        ("medium", IconShape::Medium),
        ("small", IconShape::Small),
        ("mini", IconShape::Mini),
    ] {
        let expected = &spec["iconSizes"][name];
        let (padding, radius) = shape.metrics();
        assert_eq!(numbers(&expected["padding"]), [padding], "{name}");
        assert_eq!(numbers(&expected["radius"]), radius, "{name}");
        assert_eq!(numbers(&expected["size"]), [ICON_SIZE + 2.0 * padding]);
    }
    let spec = &spec["modeSwitch"];
    let underline = &spec["underline"];
    assert_eq!(numbers(&spec["height"]), [segments::HEIGHT]);
    assert_eq!(numbers(&spec["padding"]), segments::PADDING.map(f32::from));
    assert_eq!(numbers(&spec["radius"]), segments::RADIUS);
    assert_eq!(numbers(&spec["dividerWidth"]), [segments::DIVIDER]);
    assert_eq!(numbers(&underline["height"]), [segments::UNDERLINE]);
    assert_eq!(
        numbers(&underline["inset"]),
        segments::UNDERLINE_INSET.map(f32::from)
    );
    assert_eq!(numbers(&underline["radius"]), [segments::UNDERLINE_RADIUS]);
    for (name, kind) in [
        ("frame", segments::FRAME),
        ("chosen", segments::CHOSEN),
        ("other", segments::OTHER),
    ] {
        let expected = match spec[name].as_str() {
            Some("secondary") => Kind::Secondary,
            Some("selected") => Kind::Selected,
            Some("text") => Kind::Text,
            other => panic!("沒有這種樣式：{other:?}"),
        };
        assert_eq!(kind, expected, "{name}");
    }
}

#[test]
fn colors_match_the_button_spec_in_every_state() {
    let spec = spec();
    for (theme, dark) in [("dark", true), ("light", false)] {
        for (name, kind) in [
            ("primary", Kind::Primary),
            ("secondary", Kind::Secondary),
            ("chip", Kind::Secondary),
            ("text", Kind::Text),
            ("danger", Kind::Danger),
            ("selected", Kind::Selected),
            ("selectedRow", Kind::SelectedRow),
            ("icon", Kind::Icon),
        ] {
            for (state, status) in STATES {
                let expected = &spec["themes"][theme][name][state];
                let Paint {
                    background,
                    text,
                    border,
                } = paint(dark, kind, status);
                let what = format!("{theme} {name} {state}");
                assert_same(background, color(&expected["background"]), &what);
                assert_same(Some(text), color(&expected["text"]), &what);
                assert_same(border, color(&expected["border"]), &what);
            }
        }
    }
    assert!((DISABLED_ALPHA - numbers(&spec["disabledAlpha"])[0]).abs() < f32::EPSILON);
}

#[test]
fn text_stays_readable_in_every_enabled_state() {
    for (scheme, dark) in [(&DARK, true), (&LIGHT, false)] {
        for kind in [
            Kind::Primary,
            Kind::Secondary,
            Kind::Text,
            Kind::Danger,
            Kind::Selected,
            Kind::SelectedRow,
            Kind::Icon,
        ] {
            for status in [Status::Active, Status::Hovered, Status::Pressed] {
                let paint = paint(dark, kind, status);
                let grounds = paint
                    .background
                    .map_or(vec![scheme.window, scheme.reading], |color| vec![color]);
                for ground in grounds {
                    let ratio = contrast(paint.text, ground);
                    assert!(ratio >= 4.5, "{kind:?} {status:?}：{ratio}");
                }
            }
        }
    }
}

#[test]
fn every_icon_is_a_single_colour_drawing_with_its_own_id() {
    for (index, icon) in Icon::ALL.iter().enumerate() {
        assert!(
            Icon::ALL[..index]
                .iter()
                .all(|other| other.id() != icon.id())
        );
    }
}
