#![cfg(windows)]

use iced::font::{Family, Style, Weight};
use iced_test::renderer::graphics::text::{cosmic_text, font_system};

use crate::render::font::Face;
use crate::render::model::Node;

fn attrs(face: Face) -> cosmic_text::Attrs<'static> {
    let font = face.font();
    let Family::Name(name) = font.family else {
        panic!("字型應指定名稱：{font:?}");
    };
    cosmic_text::Attrs::new()
        .family(cosmic_text::Family::Name(name))
        .weight(cosmic_text::Weight(if font.weight == Weight::Bold {
            700
        } else {
            400
        }))
        .style(if font.style == Style::Italic {
            cosmic_text::Style::Italic
        } else {
            cosmic_text::Style::Normal
        })
}

fn shaped_families(text: &str, face: Face) -> Vec<(char, u16, String)> {
    assert!(crate::render::load_fonts(), "內建字型應可載入");
    let mut guard = font_system().write().expect("字型系統鎖可取得");
    let fonts = guard.raw();
    let mut buffer = cosmic_text::Buffer::new(fonts, cosmic_text::Metrics::new(16.0, 20.0));
    buffer.set_text(
        fonts,
        text,
        &attrs(face),
        cosmic_text::Shaping::Advanced,
        None,
    );
    buffer.shape_until_scroll(fonts, false);
    let mut result = Vec::new();
    for run in buffer.layout_runs() {
        for glyph in run.glyphs {
            let ch = run.text[glyph.start..glyph.end]
                .chars()
                .next()
                .unwrap_or(' ');
            let family = fonts
                .db()
                .face(glyph.font_id)
                .and_then(|face| face.families.first().map(|(name, _)| name.clone()))
                .unwrap_or_default();
            result.push((ch, glyph.glyph_id, family));
        }
    }
    result
}

fn assert_shaped_by_own_font(text: &str, face: Face) {
    assert_shaped(text, face, |_| false);
}

fn assert_shaped(text: &str, face: Face, may_fall_back: impl Fn(char) -> bool) {
    let Family::Name(expected) = face.font().family else {
        panic!("字型應指定名稱");
    };
    for (ch, glyph, family) in shaped_families(text, face) {
        if ch.is_whitespace() {
            continue;
        }
        assert_ne!(glyph, 0, "{face:?} 中「{ch}」缺字");
        if family != expected && may_fall_back(ch) {
            assert!(
                family.starts_with("Microsoft JhengHei"),
                "「{ch}」用了 {family}"
            );
            continue;
        }
        assert_eq!(family, expected, "{face:?} 中「{ch}」改用了後備字型");
    }
}

#[test]
fn every_face_is_installed_and_shapes_its_own_script() {
    assert_shaped_by_own_font("臺灣說骨直角，「引號」。", Face::Body);
    assert_shaped_by_own_font("粗體中文 Bold", Face::Bold);
    assert_shaped_by_own_font("書庫索引 Heading ヴワルビジター", Face::Heading);
    assert_shaped_by_own_font("ヴワルビジター", Face::Body);
    assert_shaped_by_own_font("emphasis text", Face::LatinItalic);
    assert_shaped_by_own_font("bold italic", Face::LatinBoldItalic);
    assert_shaped_by_own_font("fn main() { let x = 1; }", Face::Mono);
    assert_shaped_by_own_font("pub struct Bold", Face::MonoBold);
    assert_shaped_by_own_font("// comment", Face::MonoItalic);
}

#[test]
fn monospace_face_has_equal_advance_for_ascii() {
    assert!(crate::render::load_fonts(), "內建字型應可載入");
    let mut guard = font_system().write().expect("字型系統鎖可取得");
    let fonts = guard.raw();
    let mut buffer = cosmic_text::Buffer::new(fonts, cosmic_text::Metrics::new(16.0, 20.0));
    buffer.set_text(
        fonts,
        "iiii\nWWWW",
        &attrs(Face::Mono),
        cosmic_text::Shaping::Advanced,
        None,
    );
    buffer.shape_until_scroll(fonts, false);
    let widths: Vec<f32> = buffer.layout_runs().map(|run| run.line_w).collect();
    assert_eq!(widths.len(), 2);
    assert!(
        (widths[0] - widths[1]).abs() < 0.01,
        "等寬字型的 i 與 W 寬度應相同：{widths:?}"
    );
}

#[test]
fn every_code_run_in_showcase_is_shaped_without_fallback() {
    let page = super::page(crate::render::tests::SAMPLE);
    let mut checked = 0;
    for index in 0..page.len() {
        for node in page.nodes(index) {
            if let Node::Code(code) = node {
                for run in &code.runs {
                    let piece = code.text[run.range.clone()].trim();
                    if !piece.is_empty() {
                        assert_shaped(piece, run.face, |ch| !ch.is_ascii());
                        checked += 1;
                    }
                }
            }
        }
    }
    assert!(checked > 10);
}

#[test]
#[ignore = "量測字型載入：cargo test --release -p voile-app perf_loading_bundled_fonts -- --ignored --nocapture"]
fn perf_loading_bundled_fonts() {
    let start = std::time::Instant::now();
    let faces = font_system()
        .write()
        .expect("字型系統鎖可取得")
        .raw()
        .db()
        .len();
    let system = start.elapsed();
    let start = std::time::Instant::now();
    assert!(crate::render::load_fonts(), "內建字型應可載入");
    let bundled = start.elapsed();
    println!("系統字型 {faces} 個：{system:?}；載入內建字型：{bundled:?}");
}
