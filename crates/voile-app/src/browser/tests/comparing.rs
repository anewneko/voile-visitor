use std::fs;
use std::path::PathBuf;

use iced::Settings;
use iced_test::simulator::Simulator;
use voile_core::diff::Side;
use voile_core::draft::{ContentHash, Draft};

use super::harness::{Files, Harness};
use crate::browser::Message;
use crate::conflict::{Choice, Prompt};
use crate::render::DEFAULT_FONT;

const ORIGINAL: &str = "# 標題\n\n第一段。\n\n中間不變。\n\n第三段。\n";
const THEIRS: &str = "# 標題\n\n第一段。\n\n中間不變。\n\n第三段，AI 改的。\n";

fn clicks(harness: &Harness, label: &str) -> Vec<Message> {
    let settings = Settings {
        default_font: DEFAULT_FONT,
        fonts: crate::render::bundled_fonts(),
        ..Settings::default()
    };
    let mut ui = Simulator::with_size(settings, (1000.0, 700.0), harness.browser.view());
    ui.click(label)
        .unwrap_or_else(|_| panic!("找得到「{label}」"));
    ui.into_messages()
        .filter(|message| !matches!(message, Message::DragEnded))
        .collect()
}

fn conflicted() -> (Files, PathBuf, Harness) {
    let files = Files::new();
    let path = files.write("a.md", ORIGINAL);
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.type_at_start(1, "我改的");
    fs::write(&path, THEIRS).unwrap();
    harness.send(Message::Save);
    assert_eq!(
        harness.prompt(),
        Some(Prompt::SaveConflict { closing: false })
    );
    (files, path, harness)
}

fn is_comparing(harness: &Harness) -> bool {
    matches!(harness.prompt(), Some(Prompt::Compare(_)))
}

#[test]
fn the_conflict_card_opens_the_comparison_and_cancel_goes_back_to_the_card() {
    let (_files, _path, mut harness) = conflicted();
    let id = harness.active().id;
    assert_eq!(
        clicks(&harness, "比對…"),
        [Message::Prompt(id, Choice::Compare)]
    );
    harness.choose(Choice::Compare);
    assert!(is_comparing(&harness));
    assert_eq!(
        clicks(&harness, "取消"),
        [Message::Prompt(id, Choice::Cancel)]
    );
    harness.send(Message::Escape);
    assert_eq!(
        harness.prompt(),
        Some(Prompt::SaveConflict { closing: false })
    );
    harness.send(Message::Escape);
    assert!(!harness.loaded().editor.is_editing());
    harness.send(Message::Escape);
    assert_eq!(harness.prompt(), None);
    assert!(harness.active().is_modified());
}

#[test]
fn applying_waits_until_every_hunk_is_chosen() {
    let (_files, _path, mut harness) = conflicted();
    let id = harness.active().id;
    harness.choose(Choice::Compare);
    assert_eq!(clicks(&harness, "套用合併結果"), []);
    harness.choose(Choice::Apply);
    assert!(is_comparing(&harness));
    assert_eq!(
        clicks(&harness, "採用左邊"),
        [Message::Prompt(id, Choice::Pick(0, Side::Mine))]
    );
    harness.choose(Choice::Pick(0, Side::Mine));
    assert_eq!(clicks(&harness, "套用合併結果"), []);
    harness.choose(Choice::Pick(1, Side::Theirs));
    assert_eq!(
        clicks(&harness, "套用合併結果"),
        [Message::Prompt(id, Choice::Apply)]
    );
}

#[test]
fn the_merge_goes_back_to_the_tab_for_editing_and_saves_without_a_new_conflict() {
    let (_files, path, mut harness) = conflicted();
    harness.choose(Choice::Compare);
    harness.choose(Choice::Pick(0, Side::Mine));
    harness.choose(Choice::Pick(1, Side::Theirs));
    harness.choose(Choice::Apply);
    let merged = "# 標題\n\n我改的第一段。\n\n中間不變。\n\n第三段，AI 改的。\n";
    assert_eq!(harness.prompt(), None);
    assert_eq!(harness.loaded().document.source(), merged);
    assert!(harness.active().is_modified());
    assert!(harness.status().starts_with("已套用合併結果"));
    assert_eq!(fs::read_to_string(&path).unwrap(), THEIRS);
    let draft = harness.store().load(&path).unwrap().unwrap();
    assert_eq!(
        (draft.text.as_str(), draft.base),
        (merged, ContentHash::of(THEIRS))
    );

    harness.type_at_start(0, "新");
    harness.send(Message::Save);
    assert_eq!(harness.prompt(), None);
    assert_eq!(fs::read_to_string(&path).unwrap(), format!("新{merged}"));
    assert!(!harness.active().is_modified());
}

#[test]
fn undoing_the_merge_returns_to_the_file_version() {
    let (_files, path, mut harness) = conflicted();
    harness.choose(Choice::Compare);
    harness.choose(Choice::PickAll(Side::Mine));
    harness.choose(Choice::Apply);
    assert!(harness.active().is_modified());
    harness.send(Message::UndoKey { redo: false });
    assert_eq!(harness.loaded().document.source(), THEIRS);
    assert!(!harness.active().is_modified());
    assert_eq!(harness.store().load(&path).unwrap(), None);
}

#[test]
fn taking_every_hunk_from_the_file_leaves_nothing_to_save() {
    let (_files, path, mut harness) = conflicted();
    harness.choose(Choice::Compare);
    harness.choose(Choice::PickAll(Side::Theirs));
    harness.choose(Choice::Apply);
    assert_eq!(harness.loaded().document.source(), THEIRS);
    assert!(!harness.active().is_modified());
    assert_eq!(harness.store().load(&path).unwrap(), None);
    assert!(harness.status().starts_with("合併結果和檔案相同"));
}

#[test]
fn unchanged_lines_far_from_a_hunk_are_folded() {
    let files = Files::new();
    let lines: Vec<String> = (1..=20).map(|n| format!("第 {n} 行\n\n")).collect();
    let original = lines.concat();
    let path = files.write("a.md", &original);
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.type_at_start(0, "我改的");
    fs::write(&path, original.replace("第 20 行", "第二十行")).unwrap();
    harness.send(Message::Save);
    harness.choose(Choice::Compare);
    let settings = Settings {
        default_font: DEFAULT_FONT,
        fonts: crate::render::bundled_fonts(),
        ..Settings::default()
    };
    let mut ui = Simulator::with_size(settings, (1000.0, 700.0), harness.browser.view());
    assert!(ui.find("共 2 段差異，已選 0 段").is_ok());
    assert!(ui.find("⋯ 相同的 31 行 ⋯").is_ok());
}

#[test]
fn a_conflict_while_closing_keeps_the_tab_open_after_applying() {
    let files = Files::new();
    let path = files.write("a.md", ORIGINAL);
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.type_at_start(1, "我改的");
    fs::write(&path, THEIRS).unwrap();
    harness.send(Message::CloseActiveTab);
    harness.choose(Choice::Save);
    assert_eq!(
        harness.prompt(),
        Some(Prompt::SaveConflict { closing: true })
    );
    harness.choose(Choice::Compare);
    harness.send(Message::Escape);
    assert_eq!(
        harness.prompt(),
        Some(Prompt::SaveConflict { closing: true })
    );
    harness.choose(Choice::Compare);
    harness.choose(Choice::PickAll(Side::Mine));
    harness.choose(Choice::Apply);
    assert_eq!(harness.browser.tabs.len(), 1);
    assert_eq!(harness.prompt(), None);
    assert!(harness.active().is_modified());
    assert_eq!(fs::read_to_string(&path).unwrap(), THEIRS);
}

#[test]
fn a_missing_file_keeps_the_card_and_explains() {
    let (_files, path, mut harness) = conflicted();
    fs::remove_file(&path).unwrap();
    harness.choose(Choice::Compare);
    assert_eq!(
        harness.prompt(),
        Some(Prompt::SaveConflict { closing: false })
    );
    assert!(harness.status().starts_with("無法比對"));
}

#[test]
fn an_old_draft_can_be_compared_with_the_file() {
    let files = Files::new();
    let path = files.write("a.md", THEIRS);
    let mut harness = Harness::new(&[]);
    let mine = "# 標題\n\n我的第一段。\n\n中間不變。\n\n第三段。\n";
    let draft = Draft::new(path.clone(), ContentHash::of(ORIGINAL), mine.to_owned());
    harness.store().save(&draft).unwrap();
    harness.send(Message::FilesChosen(vec![path.clone()]));
    let id = harness.active().id;
    assert_eq!(
        clicks(&harness, "比對…"),
        [Message::Prompt(id, Choice::Compare)]
    );
    harness.choose(Choice::Compare);
    harness.send(Message::Escape);
    assert!(matches!(
        harness.prompt(),
        Some(Prompt::DraftConflict { .. })
    ));
    harness.choose(Choice::Compare);
    harness.choose(Choice::Pick(0, Side::Mine));
    harness.choose(Choice::Pick(1, Side::Theirs));
    harness.choose(Choice::Apply);
    let merged = "# 標題\n\n我的第一段。\n\n中間不變。\n\n第三段，AI 改的。\n";
    assert_eq!(harness.loaded().document.source(), merged);
    let stored = harness.store().load(&path).unwrap().unwrap();
    assert_eq!(
        (stored.text.as_str(), stored.base),
        (merged, ContentHash::of(THEIRS))
    );
    harness.send(Message::Save);
    assert_eq!(fs::read_to_string(&path).unwrap(), merged);
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app compare_snapshots -- --ignored --nocapture"]
fn compare_snapshots() {
    let dir = std::env::temp_dir().join("voile-wph-snapshots");
    let _ = fs::remove_dir_all(&dir);
    let files = Files::new();
    let original = include_str!("../../../tests/fixtures/showcase.md");
    let path = files.write("筆記.md", original);
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.type_at_start(1, "我改的標題：");
    harness.type_at_start(2, "這一句是我在分頁裡加的，");
    let theirs = original
        .replacen("\n\n", "\n\nAI 在第一段前面加了一行說明。\n\n", 1)
        .replace("程式碼", "原始碼");
    fs::write(&path, theirs).unwrap();
    harness.send(Message::Save);
    let shoot = |harness: &Harness, name: &str| {
        let settings = Settings {
            default_font: DEFAULT_FONT,
            fonts: crate::render::bundled_fonts(),
            ..Settings::default()
        };
        let theme = harness.browser.theme();
        let mut ui = Simulator::with_size(settings, (1000.0, 700.0), harness.browser.view());
        let snapshot = ui.snapshot(&theme).expect("可截圖");
        assert!(
            snapshot
                .matches_image(dir.join(format!("{name}.png")))
                .expect("可寫入")
        );
    };
    shoot(&harness, "card");
    harness.choose(Choice::Compare);
    shoot(&harness, "compare-light");
    harness.choose(Choice::Pick(0, Side::Mine));
    harness.choose(Choice::Pick(1, Side::Theirs));
    shoot(&harness, "compare-picked-light");
    harness.send(Message::ToggleTheme);
    shoot(&harness, "compare-picked-dark");
    eprintln!("截圖：{}", dir.display());
}
