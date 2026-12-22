use iced::{Event, Point, Settings, mouse};
use iced_test::simulator::Simulator;

use super::harness::{Files, Harness};
use crate::browser::{Browser, Message};
use crate::render::{self, DEFAULT_FONT};

const WINDOW: (f32, f32) = (1000.0, 700.0);

fn settings() -> Settings {
    Settings {
        default_font: DEFAULT_FONT,
        fonts: crate::render::bundled_fonts(),
        ..Settings::default()
    }
}

fn press(button: mouse::Button, at: Point) -> Vec<Event> {
    vec![
        Event::Mouse(mouse::Event::CursorMoved { position: at }),
        Event::Mouse(mouse::Event::ButtonPressed(button)),
        Event::Mouse(mouse::Event::ButtonReleased(button)),
    ]
}

fn click_first_block(browser: &Browser, button: mouse::Button, dx: f32) -> Vec<Message> {
    let tab = browser.active_tab().expect("有分頁");
    let page = &tab.content.loaded().expect("已載入").page;
    let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
    let id = page.container_id(0).cloned().expect("有區塊");
    let bounds = ui.find(id).expect("找得到區塊").bounds();
    let at = Point::new(bounds.x + dx, bounds.y + 10.0);
    ui.point_at(at);
    let _ = ui.simulate(press(button, at));
    ui.into_messages()
        .filter(|message| !matches!(message, Message::DragEnded))
        .collect()
}

fn link_clicked(target: &str) -> Message {
    Message::Page(render::Message::LinkClicked(target.to_owned()))
}

#[test]
fn middle_click_on_a_link_is_wrapped_in_new_tab_markers() {
    let files = Files::new();
    let a = files.write("a.md", "[另一份](b.md) 後面的文字\n");
    let harness = Harness::new(&[a]);
    assert_eq!(
        click_first_block(&harness.browser, mouse::Button::Middle, 6.0),
        [
            Message::MiddleClick(true),
            link_clicked("b.md"),
            Message::MiddleClick(false)
        ]
    );
    assert_eq!(
        click_first_block(&harness.browser, mouse::Button::Left, 6.0),
        [link_clicked("b.md")]
    );
}

#[test]
fn middle_click_outside_links_does_nothing() {
    let files = Files::new();
    let a = files.write("a.md", "一般的文字，後面才是 [連結](b.md)\n");
    let harness = Harness::new(&[a]);
    assert_eq!(
        click_first_block(&harness.browser, mouse::Button::Middle, 6.0),
        Vec::<Message>::new()
    );
}

#[test]
fn clicking_a_tab_title_presses_that_tab() {
    let files = Files::new();
    let paths = [
        files.write("第一份.md", "# 一\n"),
        files.write("第二份.md", "# 二\n"),
    ];
    let harness = Harness::new(&paths);
    let second = harness.browser.tabs[1].id;
    let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
    let _ = ui.click("第二份.md").expect("找得到分頁標題");
    let messages: Vec<Message> = ui.into_messages().collect();
    assert!(
        messages.contains(&Message::TabPressed(second)),
        "{messages:?}"
    );
}

#[test]
fn not_found_and_welcome_pages_explain_what_to_do() {
    let files = Files::new();
    let missing = files.path("不見了.md");
    let harness = Harness::new(std::slice::from_ref(&missing));
    let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
    assert!(ui.find("找不到這份文件").is_ok());
    assert!(ui.find(missing.display().to_string().as_str()).is_ok());
    let empty = Harness::new(&[]);
    let mut ui = Simulator::with_size(settings(), WINDOW, empty.browser.view());
    assert!(ui.find("ヴワルビジター").is_ok());
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app browser_snapshots -- --ignored --nocapture"]
fn browser_snapshots() {
    let dir = std::env::temp_dir().join("voile-wp4-snapshots");
    let _ = std::fs::remove_dir_all(&dir);
    let files = Files::new();
    let sample = files.write(
        "範例 文件.md",
        include_str!("../../../tests/fixtures/showcase.md"),
    );
    let missing = files.path("不見了.md");
    let mut harness = Harness::new(&[sample, missing]);
    let mut shots = vec![("page-light", harness.browser.active.expect("有分頁"))];
    shots.push(("missing-light", harness.browser.tabs[1].id));
    for (name, id) in shots {
        harness.send(Message::TabPressed(id));
        harness.send(Message::DragEnded);
        let theme = harness.browser.theme();
        let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
        let snapshot = ui.snapshot(&theme).expect("可截圖");
        assert!(
            snapshot
                .matches_image(dir.join(format!("{name}.png")))
                .expect("可寫入")
        );
    }
    harness.send(Message::ToggleTheme);
    harness.send(Message::TabPressed(harness.browser.tabs[0].id));
    let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
    let snapshot = ui.snapshot(&crate::theme::theme(true)).expect("可截圖");
    assert!(
        snapshot
            .matches_image(dir.join("page-dark.png"))
            .expect("可寫入")
    );
    let empty = Harness::new(&[]);
    let mut ui = Simulator::with_size(settings(), WINDOW, empty.browser.view());
    let snapshot = ui.snapshot(&crate::theme::theme(false)).expect("可截圖");
    assert!(
        snapshot
            .matches_image(dir.join("welcome.png"))
            .expect("可寫入")
    );
    eprintln!("截圖：{}", dir.display());
}
