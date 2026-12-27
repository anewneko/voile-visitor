use std::fs;
use std::path::Path;

use iced::widget::Id;
use iced::{Event, Point, Rectangle, Size, mouse};
use iced_test::selector::Candidate;
use iced_test::simulator::Simulator;
use voile_core::draft::{ContentHash, Draft};

use super::harness::{Files, Harness};
use super::icons::icons;
use super::search::{settings, with_libraries};
use super::split::{split, split_open};
use crate::browser::label::LOCK_ID;
use crate::browser::mode::Mode;
use crate::browser::settings::{Section, SettingsMessage};
use crate::browser::sidebar::SidebarMessage;
use crate::browser::split::SplitMessage;
use crate::browser::tab_menu::TabMenuMessage;
use crate::browser::view::{LOGO_ID, WELCOME_ID, WELCOME_PAGE_ID};
use crate::browser::{Browser, Message};
use crate::theme::Icon;

const WINDOW: Size = Size::new(1000.0, 700.0);
const LONG_NAME: &str = "一個名稱非常非常長而且一定會被分頁寬度截斷的檔案.md";
const MANAGE: &str = "管理書庫…";
const ABOUT: &str = "關於 Voile Visitor（F1）";
const NO_LIBRARY: &str = "還沒有書庫。新增書庫後，其中的文件會建立索引。";

fn all(browser: &Browser, wanted: impl Fn(&Candidate<'_>) -> bool + Sync) -> Vec<Rectangle> {
    let mut found = Vec::new();
    let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
    let _ = ui.find(|candidate: Candidate<'_>| -> Option<()> {
        if wanted(&candidate) {
            found.push(candidate.bounds());
        }
        None
    });
    found
}

fn locks(browser: &Browser) -> Vec<Rectangle> {
    let lock = Id::new(LOCK_ID);
    all(browser, move |candidate| candidate.id() == Some(&lock))
}

fn texts(browser: &Browser, label: &str) -> Vec<Rectangle> {
    all(
        browser,
        |candidate| matches!(candidate, Candidate::Text { content, .. } if *content == label),
    )
}

fn logo(browser: &Browser, width: f32) -> Rectangle {
    let size = Size::new(width, WINDOW.height);
    let mut ui = Simulator::with_size(settings(), size, browser.view());
    ui.find(Id::new(LOGO_ID)).expect("找得到標誌").bounds()
}

fn assert_close(left: f32, right: f32) {
    assert!((left - right).abs() < 0.5, "{left} 與 {right}");
}

#[test]
fn a_locked_tab_shows_the_dot_the_lock_and_the_name_in_that_order() {
    let files = Files::new();
    let paths = [
        files.write("a.md", "第一段\n"),
        files.write("b.md", "# 乙\n"),
    ];
    let mut harness = Harness::new(&paths);
    harness.send(Message::TabPressed(harness.browser.tabs[0].id));
    harness.send(Message::DragEnded);
    assert_eq!(locks(&harness.browser), []);
    let unlocked = texts(&harness.browser, "a.md")[0];
    harness.type_at_start(0, "新");
    harness.send(Message::ToggleLock);
    let browser = &harness.browser;
    let [lock] = locks(browser)[..] else {
        panic!("只有鎖定的分頁有鎖")
    };
    let dot = icons(browser, Icon::Unsaved)[0];
    let name = texts(browser, "a.md")[0];
    assert!(dot.x + dot.width <= lock.x && lock.x + lock.width <= name.x);
    assert_close(lock.width, 16.0);
    assert_close(lock.height, 16.0);
    assert_close(lock.center_y(), name.center_y());
    assert_close(name.y, unlocked.y);
    harness.send(Message::ToggleLock);
    assert_eq!(locks(&harness.browser), []);
}

#[test]
fn both_split_headers_and_their_tabs_show_the_lock() {
    let files = Files::new();
    let (mut harness, _, _) = split_open(&files, &["a.md", "b.md"]);
    harness.send(Message::ToggleLock);
    assert_eq!(locks(&harness.browser).len(), 2);
    harness.send(split(SplitMessage::Switch));
    harness.send(Message::ToggleLock);
    assert_eq!(locks(&harness.browser).len(), 4);
}

#[test]
fn the_lock_does_not_move_the_close_button_of_a_truncated_tab() {
    let files = Files::new();
    let path = files.write(LONG_NAME, "# 甲\n");
    let mut harness = Harness::new(&[path]);
    let before = icons(&harness.browser, Icon::Close)[0];
    harness.send(Message::ToggleLock);
    assert_eq!(locks(&harness.browser).len(), 1);
    assert_eq!(icons(&harness.browser, Icon::Close)[0], before);
}

#[test]
fn the_lock_takes_clicks_like_the_rest_of_the_tab() {
    let files = Files::new();
    let mut harness = Harness::new(&[files.write("a.md", "# 甲\n")]);
    harness.send(Message::ToggleLock);
    let id = harness.active().id;
    let at: Point = locks(&harness.browser)[0].center();
    for (button, expected) in [
        (mouse::Button::Left, Message::TabPressed(id)),
        (mouse::Button::Middle, Message::CloseTab(id)),
        (
            mouse::Button::Right,
            Message::TabMenu(TabMenuMessage::Open(id)),
        ),
    ] {
        let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
        ui.point_at(at);
        let _ = ui.simulate([
            Event::Mouse(mouse::Event::CursorMoved { position: at }),
            Event::Mouse(mouse::Event::ButtonPressed(button)),
        ]);
        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(messages.contains(&expected), "{messages:?}");
    }
}

#[test]
fn the_logo_keeps_its_proportions_and_gives_way_to_the_pass_when_too_narrow() {
    let mut harness = Harness::new(&[]);
    harness.send(Message::Sidebar(SidebarMessage::Toggle));
    for (width, expected) in [
        (1000.0, 240.0),
        (288.0, 240.0),
        (250.0, 202.0),
        (208.0, 160.0),
    ] {
        let logo = logo(&harness.browser, width);
        assert_close(logo.width, expected);
        assert_close(logo.height, expected * 26.0 / 137.0);
        assert!(logo.x >= 24.0 && logo.x + logo.width <= width - 24.0);
    }
    let pass = logo(&harness.browser, 200.0);
    assert_close(pass.width, 40.0);
    assert_close(pass.height, 52.0);
}

#[test]
fn the_draft_list_and_the_library_summary_share_a_left_edge() {
    let files = Files::new();
    let harness = with_draft(&files, Harness::new(&[]));
    let drafts = texts(&harness.browser, "未存的草稿")[0];
    let library = texts(&harness.browser, NO_LIBRARY)[0];
    assert_close(drafts.x, library.x);
}

fn welcome_size(ui: &mut Simulator<'_, Message>) -> (Rectangle, Rectangle) {
    let id = Id::new(WELCOME_PAGE_ID);
    ui.find(move |candidate: Candidate<'_>| match candidate {
        Candidate::Scrollable {
            id: Some(found),
            bounds,
            content_bounds,
            ..
        } if *found == id => Some((bounds, content_bounds)),
        _ => None,
    })
    .expect("找得到歡迎頁")
}

fn text_of(ui: &mut Simulator<'_, Message>, label: &'static str) -> (Rectangle, Option<Rectangle>) {
    ui.find(move |candidate: Candidate<'_>| match candidate {
        Candidate::Text {
            content,
            bounds,
            visible_bounds,
            ..
        } if content == label => Some((bounds, visible_bounds)),
        _ => None,
    })
    .unwrap_or_else(|_| panic!("找得到「{label}」"))
}

fn scroll_to_end(ui: &mut Simulator<'_, Message>) {
    let (shown, _) = welcome_size(ui);
    ui.point_at(Point::new(shown.x + 4.0, shown.center_y()));
    let _ = ui.simulate([Event::Mouse(mouse::Event::WheelScrolled {
        delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -5000.0 },
    })]);
}

#[test]
fn a_roomy_welcome_page_is_centred_and_does_not_scroll() {
    let files = Files::new();
    let mut harness = with_draft(&files, Harness::new(&[]));
    harness.send(Message::Sidebar(SidebarMessage::Toggle));
    for width in [1000.0, 700.0] {
        let size = Size::new(width, 900.0);
        let mut ui = Simulator::with_size(settings(), size, harness.browser.view());
        let (shown, content) = welcome_size(&mut ui);
        assert_close(shown.height, content.height);
        assert_close(shown.width, width);
        let area = ui.find(Id::new(WELCOME_ID)).expect("找得到歡迎頁").bounds();
        assert!(area.height > shown.height);
        assert_close(shown.center_y(), area.center_y());
    }
}

#[test]
fn a_cramped_welcome_page_scrolls_down_to_the_about_button() {
    let files = Files::new();
    let harness = with_draft(&files, Harness::new(&[]));
    let mut roomy = Simulator::with_size(
        settings(),
        Size::new(1000.0, 1000.0),
        harness.browser.view(),
    );
    let sizes = [MANAGE, ABOUT].map(|label| text_of(&mut roomy, label).0.size());
    for size in [Size::new(520.0, 760.0), Size::new(520.0, 400.0)] {
        let mut ui = Simulator::with_size(settings(), size, harness.browser.view());
        let (shown, content) = welcome_size(&mut ui);
        assert!(content.height > shown.height, "{size:?} 放不下才要捲動");
        for (label, expected) in [MANAGE, ABOUT].into_iter().zip(sizes) {
            assert_eq!(text_of(&mut ui, label).0.size(), expected, "{label}");
        }
        scroll_to_end(&mut ui);
        let (about, visible) = text_of(&mut ui, ABOUT);
        let visible = visible.expect("看得到關於");
        assert_close(visible.height, about.height);
        assert_close(visible.width, about.width);
        let _ = ui.click(ABOUT).expect("按得到關於");
        let about = Message::Settings(SettingsMessage::Open(Section::About));
        assert!(ui.into_messages().any(|message| message == about));
    }
}

fn with_draft(files: &Files, mut harness: Harness) -> Harness {
    for name in ["筆記/讀書筆記.md", "筆記/十二月.md"] {
        let path = files.write(name, "# 舊\n");
        let draft = Draft::new(path, ContentHash::of("# 舊\n"), "# 草稿\n".to_owned());
        harness.store().save(&draft).unwrap();
    }
    harness.browser.refresh_waiting_drafts();
    let listed = harness.browser.take_deferred();
    harness.drive(listed);
    assert_eq!(harness.browser.waiting_drafts.len(), 2);
    harness.send(Message::DragEnded);
    harness
}

fn snap(harness: &mut Harness, dir: &Path, name: &str, size: Size) {
    snap_after(harness, dir, name, size, |_| {});
}

fn snap_after(
    harness: &mut Harness,
    dir: &Path,
    name: &str,
    size: Size,
    prepare: fn(&mut Simulator<'_, Message>),
) {
    for dark in [false, true] {
        if harness.browser.dark != dark {
            harness.send(Message::ToggleTheme);
        }
        let mut ui = Simulator::with_size(settings(), size, harness.browser.view());
        prepare(&mut ui);
        let snapshot = ui.snapshot(&harness.browser.theme()).expect("可截圖");
        let theme = if dark { "dark" } else { "light" };
        let file = dir.join(format!("{name}-{theme}.png"));
        assert!(snapshot.matches_image(file).expect("可寫入"));
    }
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app artwork_snapshots -- --ignored --nocapture"]
fn artwork_snapshots() {
    let dir = std::env::temp_dir().join("voile-wpaa-snapshots");
    let _ = fs::remove_dir_all(&dir);
    let files = Files::new();
    let (mut harness, _, _) = split_open(&files, &["a.md", LONG_NAME, "c.md"]);
    for id in harness
        .browser
        .tabs
        .iter()
        .map(|tab| tab.id)
        .collect::<Vec<_>>()
    {
        harness.browser.tab_mut(id).expect("分頁還在").mode = Mode::Locked;
    }
    snap(&mut harness, &dir, "locks-split", WINDOW);
    harness.send(split(SplitMessage::Toggle));
    harness.send(Message::ToggleLock);
    harness.type_at_start(0, "新");
    harness.send(Message::ToggleLock);
    snap(&mut harness, &dir, "locks-modified", WINDOW);

    let mut plain = Harness::new(&[]);
    snap(&mut plain, &dir, "welcome-no-library", WINDOW);
    plain.send(Message::Sidebar(SidebarMessage::Toggle));
    for (name, width) in [("welcome-270", 270.0), ("welcome-200", 200.0)] {
        snap(&mut plain, &dir, name, Size::new(width, 760.0));
    }

    files.write("書庫/a.md", "# 甲\n");
    let harness = with_libraries(&files, &[], &["書庫"]);
    let mut harness = with_draft(&files, harness);
    snap(&mut harness, &dir, "welcome-drafts", WINDOW);
    let narrow = Size::new(520.0, 760.0);
    snap(&mut harness, &dir, "welcome-drafts-narrow", narrow);
    snap_after(
        &mut harness,
        &dir,
        "welcome-drafts-narrow-end",
        narrow,
        scroll_to_end,
    );
    eprintln!("截圖：{}", dir.display());
}
