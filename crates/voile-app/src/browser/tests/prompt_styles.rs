use std::fs;
use std::path::{Path, PathBuf};

use iced::widget::button::Status;
use iced::{Background, Color, Rectangle, Size, border};
use iced_test::simulator::Simulator;

use super::button_snapshots::{Shot, draw, paint};
use super::harness::{Files, Harness};
use super::links::in_library;
use super::search::settings;
use crate::browser::Message;
use crate::browser::links::{LinkMessage, RelocateMessage};
use crate::conflict::Prompt;
use crate::theme::{self, Kind, button_style};

const WINDOW: Size = Size::new(900.0, 500.0);
const SCALE: f32 = 4.0;
const PADDING: f32 = 14.0;

fn shot(dark: bool, scale: f32, file: PathBuf) -> Shot {
    Shot {
        dark,
        scale,
        size: WINDOW,
        cursor: None,
        pressed: false,
        file,
    }
}

fn set_theme(harness: &mut Harness, dark: bool) {
    if harness.browser.dark != dark {
        harness.send(Message::ToggleTheme);
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "截圖座標是小的正數"
)]
fn pixel(size: Size<u32>, rgba: &[u8], x: f32, y: f32) -> [u8; 3] {
    let [x, y] = [x, y].map(|value| (value * SCALE) as usize);
    let start = (y * size.width as usize + x) * 4;
    [rgba[start], rgba[start + 1], rgba[start + 2]]
}

fn is_color(pixel: [u8; 3], color: Color) -> bool {
    let [r, g, b, _] = color.into_rgba8();
    pixel
        .into_iter()
        .zip([r, g, b])
        .all(|(seen, wanted)| seen.abs_diff(wanted) <= 2)
}

fn drawn_kinds(harness: &Harness, labels: &[&'static str]) -> Vec<(&'static str, Option<Kind>)> {
    let dark = harness.browser.dark;
    let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
    let places: Vec<(&str, Rectangle)> = labels
        .iter()
        .map(|label| {
            let found = ui
                .find(*label)
                .unwrap_or_else(|_| panic!("找得到「{label}」"));
            (*label, found.bounds())
        })
        .collect();
    let (size, rgba) = paint(harness.browser.view(), &shot(dark, SCALE, PathBuf::new()));
    let theme = theme::theme(dark);
    places
        .into_iter()
        .map(|(label, text)| {
            let y = text.center_y();
            let edge = pixel(size, &rgba, text.x - PADDING + 0.5, y);
            let inside = pixel(size, &rgba, text.x - PADDING / 2.0, y);
            let kind = [Kind::Primary, Kind::Secondary, Kind::Danger]
                .into_iter()
                .find(|kind| {
                    let style = button_style(&theme, *kind, Status::Active, border::radius(0));
                    let Some(Background::Color(background)) = style.background else {
                        return false;
                    };
                    is_color(edge, style.border.color) && is_color(inside, background)
                });
            (label, kind)
        })
        .collect()
}

fn assert_kinds(harness: &mut Harness, expected: &[(&'static str, Kind)]) {
    let labels: Vec<&str> = expected.iter().map(|(label, _)| *label).collect();
    let expected: Vec<_> = expected
        .iter()
        .map(|(label, kind)| (*label, Some(*kind)))
        .collect();
    for dark in [false, true] {
        set_theme(harness, dark);
        assert_eq!(drawn_kinds(harness, &labels), expected, "dark = {dark}");
    }
}

fn edited(files: &Files) -> (PathBuf, Harness) {
    let path = files.write("讀書筆記.md", "# 讀書筆記\n\n原文\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.type_at_start(1, "我的");
    (path, harness)
}

fn save_conflict(files: &Files) -> Harness {
    let (path, mut harness) = edited(files);
    fs::write(&path, "# 讀書筆記\n\nAI 改過\n").expect("可寫入");
    harness.send(Message::Save);
    assert_eq!(
        harness.prompt(),
        Some(Prompt::SaveConflict { closing: false })
    );
    harness
}

fn draft_conflict(files: &Files) -> Harness {
    let path = files.write("讀書筆記.md", "# 讀書筆記\n\n原文\n");
    let drafts = files.path("drafts");
    let mut before = Harness::with_drafts(std::slice::from_ref(&path), &drafts);
    before.type_at_start(1, "我的");
    drop(before);
    fs::write(&path, "# 讀書筆記\n\nAI 改過\n").expect("可寫入");
    let harness = Harness::with_drafts(&[path], &drafts);
    assert!(matches!(
        harness.prompt(),
        Some(Prompt::DraftConflict { .. })
    ));
    harness
}

#[test]
fn taking_the_file_over_my_edits_is_drawn_as_danger() {
    let files = Files::new();
    assert_kinds(
        &mut save_conflict(&files),
        &[
            ("保留我的（覆蓋檔案）", Kind::Primary),
            ("採用檔案的（捨棄我的編輯）", Kind::Danger),
            ("比對…", Kind::Secondary),
            ("取消", Kind::Secondary),
        ],
    );
}

#[test]
fn taking_the_file_over_my_draft_is_drawn_as_danger() {
    let files = Files::new();
    assert_kinds(
        &mut draft_conflict(&files),
        &[
            ("使用我的草稿", Kind::Primary),
            ("採用檔案的（刪除草稿）", Kind::Danger),
            ("比對…", Kind::Secondary),
        ],
    );
}

#[test]
fn closing_draws_only_discard_as_danger() {
    let files = Files::new();
    let (_, mut harness) = edited(&files);
    harness.send(Message::CloseTab(harness.active().id));
    assert_eq!(harness.prompt(), Some(Prompt::Close));
    assert_kinds(
        &mut harness,
        &[
            ("儲存", Kind::Primary),
            ("保留草稿", Kind::Secondary),
            ("捨棄", Kind::Danger),
            ("取消", Kind::Secondary),
        ],
    );
}

#[test]
fn recreating_a_missing_file_is_not_drawn_as_danger() {
    let files = Files::new();
    let (path, mut harness) = edited(&files);
    fs::remove_file(&path).expect("可刪除");
    harness.send(Message::Save);
    assert_eq!(
        harness.prompt(),
        Some(Prompt::SaveMissing { closing: false })
    );
    assert_kinds(
        &mut harness,
        &[
            ("在原路徑重新建立", Kind::Primary),
            ("取消", Kind::Secondary),
        ],
    );
}

#[test]
fn moving_a_document_is_not_drawn_as_danger() {
    let files = Files::new();
    let path = files.write("books/a.md", "# 甲\n");
    let mut harness = in_library(&files, std::slice::from_ref(&path));
    let chosen = RelocateMessage::Chosen {
        tab: harness.active().id,
        from: path,
        to: Some(files.path("books/b.md")),
    };
    harness.send(Message::Links(LinkMessage::Relocate(chosen)));
    assert!(matches!(harness.prompt(), Some(Prompt::Move(_))));
    assert_kinds(
        &mut harness,
        &[("移動", Kind::Primary), ("取消", Kind::Secondary)],
    );
}

fn shoot(harness: &mut Harness, dir: &Path, name: &str) {
    for dark in [false, true] {
        set_theme(harness, dark);
        let theme = if dark { "dark" } else { "light" };
        let file = dir.join(format!("{name}-{theme}.png"));
        draw(harness.browser.view(), &shot(dark, 1.5, file));
    }
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app prompt_snapshots -- --ignored --nocapture"]
fn prompt_snapshots() {
    let dir = std::env::temp_dir().join("voile-wpan-snapshots");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("可建立資料夾");
    let blank: iced::Element<'_, Message> = iced::widget::text("").into();
    drop(Simulator::with_size(settings(), WINDOW, blank));
    let files = Files::new();
    shoot(&mut save_conflict(&files), &dir, "save-conflict");
    shoot(&mut draft_conflict(&files), &dir, "draft-conflict");
    eprintln!("截圖：{}", dir.display());
}
