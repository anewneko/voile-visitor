use std::fs;
use std::path::Path;

use iced::{Event, Point, Size, mouse};
use iced_test::selector::Candidate;
use iced_test::simulator::Simulator;

use super::harness::{Files, Harness};
use super::search::{settings, with_libraries};
use crate::browser::bookmarks::{BookmarkMessage, Pane};
use crate::browser::organize::{Edit, OrganizeMessage, Start};
use crate::browser::settings::{Section, SettingsMessage};
use crate::browser::tagging::TagMessage;
use crate::browser::zoom::ZoomMessage;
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
    Button(Icon, Message),
    Label(&'static str),
    Input(&'static str),
}

fn point_at(ui: &mut Simulator<'_, Message>, at: Point) {
    ui.point_at(at);
    let _ = ui.simulate([Event::Mouse(mouse::Event::CursorMoved { position: at })]);
}

fn press(ui: &mut Simulator<'_, Message>) {
    let _ = ui.simulate([
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
    ]);
}

fn find_all(
    browser: &Browser,
    wanted: impl Fn(&Candidate<'_>) -> bool + Send + Sync,
) -> Vec<Point> {
    let mut found = Vec::new();
    let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
    let _ = ui.find(|candidate: Candidate<'_>| -> Option<()> {
        if wanted(&candidate) {
            found.push(candidate.bounds().center());
        }
        None
    });
    found
}

fn sends(browser: &Browser, at: Point, wanted: &Message) -> bool {
    let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
    point_at(&mut ui, at);
    press(&mut ui);
    ui.into_messages().any(|message| message == *wanted)
}

fn button(browser: &Browser, icon: Icon, wanted: &Message) -> Point {
    find_all(browser, |candidate| candidate.id() == Some(&icon.id()))
        .into_iter()
        .rfind(|at| sends(browser, *at, wanted))
        .unwrap_or_else(|| panic!("沒有按下會送出 {wanted:?} 的 {icon:?}"))
}

fn input(browser: &Browser, shown: &str) -> Point {
    let found = find_all(
        browser,
        |candidate| matches!(candidate, Candidate::TextInput { state, .. } if state.text() == shown),
    );
    let [at] = found[..] else {
        panic!("「{shown}」的輸入框應該剛好一個：{found:?}");
    };
    at
}

fn label(browser: &Browser, shown: &str) -> Point {
    *find_all(
        browser,
        |candidate| matches!(candidate, Candidate::Text { content, .. } if *content == shown),
    )
    .first()
    .unwrap_or_else(|| panic!("畫面上沒有「{shown}」"))
}

fn snap(harness: &mut Harness, dir: &Path, name: &str, hover: &Hover) {
    for dark in [false, true] {
        if harness.browser.dark != dark {
            harness.send(Message::ToggleTheme);
        }
        let browser = &harness.browser;
        let at = match hover {
            Hover::Nothing => None,
            Hover::Button(icon, message) => Some(button(browser, *icon, message)),
            Hover::Label(shown) => Some(label(browser, shown)),
            Hover::Input(shown) => Some(input(browser, shown)),
        };
        let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
        if let Some(at) = at {
            point_at(&mut ui, at);
            if matches!(hover, Hover::Input(_)) {
                press(&mut ui);
            }
        }
        let snapshot = ui.snapshot(&browser.theme()).expect("可截圖");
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
    let mut harness = with_libraries(&files, std::slice::from_ref(&path), &["書庫"]);
    let edit = |change| Message::Organize(OrganizeMessage::Edit(change));
    let close_tab = Message::CloseTab(harness.active().id);
    let untag = Message::Tagging(TagMessage::Remove("筆記".to_owned()));
    let forget = Message::Bookmarks(BookmarkMessage::Remove {
        pane: Pane::Bookmarks,
        path,
    });
    let shot = |harness: &mut Harness, name: &str, hover: Hover| snap(harness, &dir, name, &hover);

    shot(
        &mut harness,
        "tab-close",
        Hover::Button(Icon::Close, close_tab),
    );
    shot(&mut harness, "tab-label", Hover::Label("書.md"));
    shot(
        &mut harness,
        "tag-remove",
        Hover::Button(Icon::Close, untag),
    );

    organize(&mut harness, OrganizeMessage::Start(Start::Split));
    shot(&mut harness, "split-name-focus", Hover::Input("甲"));
    organize(&mut harness, OrganizeMessage::Plan);
    shot(&mut harness, "split-confirm-links", Hover::Nothing);
    organize(&mut harness, OrganizeMessage::Start(Start::Merge));
    organize(
        &mut harness,
        OrganizeMessage::Edit(Edit::Add(files.path("書庫/目錄.md"))),
    );
    shot(
        &mut harness,
        "merge-filter-focus",
        Hover::Input("篩選：標題或路徑…"),
    );
    shot(
        &mut harness,
        "merge-up",
        Hover::Button(Icon::ArrowUp, edit(Edit::Shift(1, true))),
    );
    shot(
        &mut harness,
        "merge-down",
        Hover::Button(Icon::ArrowDown, edit(Edit::Shift(0, false))),
    );
    shot(
        &mut harness,
        "merge-remove",
        Hover::Button(Icon::Close, edit(Edit::Remove(0))),
    );
    organize(
        &mut harness,
        OrganizeMessage::Start(Start::Move {
            block: Some(1),
            section: false,
        }),
    );
    organize(&mut harness, OrganizeMessage::Edit(Edit::NewFile(true)));
    shot(&mut harness, "move-path-focus", Hover::Input("書-2.md"));

    harness.send(Message::Settings(SettingsMessage::Open(
        Section::Appearance,
    )));
    shot(
        &mut harness,
        "settings-smaller",
        Hover::Button(Icon::Minus, Message::Zoom(ZoomMessage::Smaller)),
    );
    shot(
        &mut harness,
        "settings-larger",
        Hover::Button(Icon::Plus, Message::Zoom(ZoomMessage::Larger)),
    );
    shot(
        &mut harness,
        "dialog-close",
        Hover::Button(Icon::Close, Message::CloseDialog),
    );

    harness.send(Message::CloseDialog);
    harness.send(Message::Bookmarks(BookmarkMessage::Toggle));
    harness.send(Message::Bookmarks(BookmarkMessage::Open(Pane::Bookmarks)));
    shot(
        &mut harness,
        "bookmark-remove",
        Hover::Button(Icon::Close, forget),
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
