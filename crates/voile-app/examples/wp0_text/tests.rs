use iced::widget::Id;
use iced::widget::text_editor::{Action, Edit};
use iced::{Settings, Theme};
use iced_test::core::{Event, input_method};
use iced_test::renderer::graphics::text::{cosmic_text, font_system};
use iced_test::simulator::Simulator;

use crate::{FONTS, Lab, Message, SAMPLE};

const JHENGHEI: &str = "Microsoft JhengHei";

fn is_han(ch: char) -> bool {
    matches!(ch, '\u{4E00}'..='\u{9FFF}' | '\u{3400}'..='\u{4DBF}')
}

fn shaped_families(text: &str, family: cosmic_text::Family<'_>) -> Vec<(char, u16, String)> {
    let mut guard = font_system().write().expect("字型系統鎖可取得");
    let fonts = guard.raw();
    let mut buffer = cosmic_text::Buffer::new(fonts, cosmic_text::Metrics::new(16.0, 20.0));
    let attrs = cosmic_text::Attrs::new().family(family);
    buffer.set_text(fonts, text, &attrs, cosmic_text::Shaping::Advanced, None);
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

#[cfg(windows)]
#[test]
fn jhenghei_is_found_by_iced_font_system() {
    let mut guard = font_system().write().expect("字型系統鎖可取得");
    let found = guard
        .raw()
        .db()
        .faces()
        .any(|face| face.families.iter().any(|(name, _)| name == JHENGHEI));
    assert!(found, "iced 的字型系統應載入系統字型中的微軟正黑體");
}

#[cfg(windows)]
#[test]
fn traditional_chinese_sample_is_shaped_with_jhenghei_without_missing_glyphs() {
    let first_line = SAMPLE.lines().next().expect("範例有內容");
    let glyphs = shaped_families(first_line, cosmic_text::Family::Name(JHENGHEI));
    let han: Vec<_> = glyphs.iter().filter(|(ch, _, _)| is_han(*ch)).collect();
    assert_ne!(han.len(), 0);
    for (ch, glyph_id, family) in han {
        assert_ne!(*glyph_id, 0, "「{ch}」缺字");
        assert_eq!(family, JHENGHEI, "「{ch}」改用了後備字型");
    }
}

#[test]
fn ime_commit_in_lab_editor_becomes_paste_action() {
    let lab = Lab::default();
    let mut ui = Simulator::new(lab.view());
    ui.click(Id::from("ime-editor")).expect("可聚焦編輯器");
    let _ = ui.simulate([
        Event::InputMethod(input_method::Event::Opened),
        Event::InputMethod(input_method::Event::Preedit(
            "ㄊㄞˊ".to_owned(),
            Some(0.."ㄊㄞˊ".len()),
        )),
        Event::InputMethod(input_method::Event::Preedit(String::new(), None)),
        Event::InputMethod(input_method::Event::Commit("臺灣".to_owned())),
    ]);
    let pasted = ui.into_messages().any(|message| {
        matches!(
            message,
            Message::EditorAction(Action::Edit(Edit::Paste(text))) if text.as_str() == "臺灣"
        )
    });
    assert!(pasted);
}

#[test]
#[ignore = "產生報告與截圖：cargo test --example wp0_text -- --ignored --nocapture"]
fn report_fallback_fonts_and_snapshots() {
    let probe = "臺灣說骨直角，ヴワル";
    for choice in FONTS {
        let family = match choice.font.family {
            iced::font::Family::Name(name) => cosmic_text::Family::Name(name),
            iced::font::Family::Monospace => cosmic_text::Family::Monospace,
            _ => cosmic_text::Family::SansSerif,
        };
        let mut used: Vec<String> = shaped_families(probe, family)
            .into_iter()
            .map(|(_, _, family)| family)
            .collect();
        used.dedup();
        eprintln!("{}：實際使用 {used:?}", choice.label);
    }

    let dir = std::env::temp_dir().join("voile-wp0-snapshots");
    let _ = std::fs::remove_dir_all(&dir);
    for (index, choice) in FONTS.into_iter().enumerate() {
        let mut lab = Lab::default();
        lab.update(Message::FontSelected(choice));
        let settings = Settings {
            default_font: FONTS[0].font,
            ..Settings::default()
        };
        let mut ui = Simulator::with_size(settings, (1000.0, 860.0), lab.view());
        ui.click(Id::from("ime-editor")).expect("可聚焦編輯器");
        let _ = ui.simulate([
            Event::InputMethod(input_method::Event::Opened),
            Event::InputMethod(input_method::Event::Preedit(
                "ㄓㄨˋㄧㄣ".to_owned(),
                Some(0.."ㄓㄨˋㄧㄣ".len()),
            )),
        ]);
        let snapshot = ui.snapshot(&Theme::Light).expect("可截圖");
        let path = dir.join(format!("font-{index}.png"));
        assert!(snapshot.matches_image(&path).expect("可寫入截圖"));
    }
    eprintln!("截圖：{}", dir.display());
}
