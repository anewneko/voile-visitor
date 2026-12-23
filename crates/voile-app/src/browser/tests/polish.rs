use std::fs;
use std::path::Path;

use iced::widget::Id;
use iced::{Event, Point, Rectangle, Size, mouse};
use iced_test::selector::Candidate;
use iced_test::simulator::Simulator;

use super::harness::{Files, Harness};
use super::search::{settings, with_libraries};
use crate::browser::bookmarks::{BookmarkMessage, Pane};
use crate::browser::organize::{Edit, OrganizeMessage, Start};
use crate::browser::settings::{Section, SettingsMessage};
use crate::browser::{Browser, Message};
use crate::conflict::Choice;
use crate::theme::Icon;

const WINDOW: Size = Size::new(1000.0, 760.0);
const TOTAL: &str = "總計更新";
const SPLIT: &str = "---\ntags: [筆記]\n---\n# 書\n\n前言。\n\n## 甲\n\n一。\n\n## 乙\n\n二。\n";

fn organize(harness: &mut Harness, message: OrganizeMessage) {
    harness.send(Message::Organize(message));
}

fn mentions(browser: &Browser, wanted: &str) -> bool {
    let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
    ui.find(|candidate: Candidate<'_>| match candidate {
        Candidate::Text { content, .. } if content.contains(wanted) => Some(()),
        _ => None,
    })
    .is_ok()
}

fn split_plan(files: &Files) -> Harness {
    let path = files.write("書庫/書.md", SPLIT);
    let mut harness = with_libraries(files, &[path], &["書庫"]);
    organize(&mut harness, OrganizeMessage::Start(Start::Split));
    organize(&mut harness, OrganizeMessage::Plan);
    assert!(mentions(&harness.browser, "會改動這些檔案"));
    harness
}

#[test]
fn the_split_confirmation_mentions_links_only_when_some_change() {
    let files = Files::new();
    assert!(!mentions(&split_plan(&files).browser, TOTAL));
    let files = Files::new();
    files.write("書庫/目錄.md", "[甲](書.md#甲)\n");
    assert!(mentions(
        &split_plan(&files).browser,
        "總計更新 1 份文件中的 1 個連結。"
    ));
}

enum Hover {
    Nothing,
    Symbol(Icon, usize),
    Label(&'static str),
    Input(usize),
}

fn places(ui: &mut Simulator<'_, Message>, wanted: &Hover) -> Vec<Rectangle> {
    let mut found = Vec::new();
    let _ = ui.find(|candidate: Candidate<'_>| -> Option<Id> {
        match (candidate, wanted) {
            (candidate, Hover::Symbol(icon, _)) if candidate.id() == Some(&icon.id()) => {
                found.push(candidate.bounds());
            }
            (
                Candidate::Text {
                    content, bounds, ..
                },
                Hover::Label(label),
            ) if content == *label => found.push(bounds),
            (Candidate::TextInput { bounds, .. }, Hover::Input(_)) => found.push(bounds),
            _ => {}
        }
        None
    });
    found
}

fn snap(harness: &mut Harness, dir: &Path, name: &str, hover: &Hover) {
    for dark in [false, true] {
        if harness.browser.dark != dark {
            harness.send(Message::ToggleTheme);
        }
        let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
        let places = places(&mut ui, hover);
        let at: Option<Point> = match hover {
            Hover::Nothing => None,
            Hover::Label(_) => Some(places[0].center()),
            Hover::Symbol(_, nth) | Hover::Input(nth) => Some(places[*nth].center()),
        };
        if let Some(at) = at {
            ui.point_at(at);
            let _ = ui.simulate([Event::Mouse(mouse::Event::CursorMoved { position: at })]);
            if matches!(hover, Hover::Input(_)) {
                let _ = ui.simulate([
                    Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                    Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
                ]);
            }
        }
        let snapshot = ui.snapshot(&harness.browser.theme()).expect("可截圖");
        let theme = if dark { "dark" } else { "light" };
        let file = dir.join(format!("{name}-{theme}.png"));
        assert!(snapshot.matches_image(file).expect("可寫入"));
    }
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app polish_snapshots -- --ignored --nocapture"]
fn polish_snapshots() {
    let dir = std::env::temp_dir().join("voile-wpac-snapshots");
    let _ = fs::remove_dir_all(&dir);
    let files = Files::new();
    let path = files.write("書庫/書.md", SPLIT);
    files.write("書庫/目錄.md", "[甲](書.md#甲) [沒有](x.md)\n");
    let mut harness = with_libraries(&files, &[path], &["書庫"]);
    let shot = |harness: &mut Harness, name: &str, hover: Hover| snap(harness, &dir, name, &hover);

    shot(&mut harness, "tab-close", Hover::Symbol(Icon::Close, 0));
    shot(&mut harness, "tab-label", Hover::Label("書.md"));
    shot(&mut harness, "tag-remove", Hover::Symbol(Icon::Close, 1));

    organize(&mut harness, OrganizeMessage::Start(Start::Split));
    shot(&mut harness, "split-name-focus", Hover::Input(2));
    organize(&mut harness, OrganizeMessage::Plan);
    shot(&mut harness, "split-confirm-links", Hover::Nothing);
    organize(&mut harness, OrganizeMessage::Start(Start::Merge));
    organize(
        &mut harness,
        OrganizeMessage::Edit(Edit::Add(files.path("書庫/目錄.md"))),
    );
    shot(&mut harness, "merge-filter-focus", Hover::Input(2));
    shot(&mut harness, "merge-up", Hover::Symbol(Icon::ArrowUp, 1));
    shot(
        &mut harness,
        "merge-down",
        Hover::Symbol(Icon::ArrowDown, 0),
    );
    shot(&mut harness, "merge-remove", Hover::Symbol(Icon::Close, 3));
    organize(
        &mut harness,
        OrganizeMessage::Start(Start::Move {
            block: Some(1),
            section: false,
        }),
    );
    organize(&mut harness, OrganizeMessage::Edit(Edit::NewFile(true)));
    shot(&mut harness, "move-path-focus", Hover::Input(2));

    harness.send(Message::Settings(SettingsMessage::Open(
        Section::Appearance,
    )));
    shot(
        &mut harness,
        "settings-smaller",
        Hover::Symbol(Icon::Minus, 0),
    );
    shot(
        &mut harness,
        "settings-larger",
        Hover::Symbol(Icon::Plus, 0),
    );
    shot(&mut harness, "dialog-close", Hover::Symbol(Icon::Close, 2));

    harness.send(Message::CloseDialog);
    harness.send(Message::Bookmarks(BookmarkMessage::Toggle));
    harness.send(Message::Bookmarks(BookmarkMessage::Open(Pane::Bookmarks)));
    shot(
        &mut harness,
        "bookmark-remove",
        Hover::Symbol(Icon::Close, 3),
    );
    harness.send(Message::CloseDialog);

    harness.type_at_start(1, "改");
    files.write("書庫/書.md", "# 書\n\n別人改的。\n");
    harness.send(Message::Save);
    harness.choose(Choice::Compare);
    shot(&mut harness, "compare", Hover::Nothing);

    let files = Files::new();
    let mut plain = split_plan(&files);
    shot(&mut plain, "split-confirm-plain", Hover::Nothing);
    eprintln!("截圖：{}", dir.display());
}
