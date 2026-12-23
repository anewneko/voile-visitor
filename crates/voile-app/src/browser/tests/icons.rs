use iced::{Event, Point, Rectangle, Size, mouse};
use iced_test::selector::Candidate;
use iced_test::simulator::Simulator;

use super::search::settings;
use crate::browser::{Browser, Message};
use crate::theme::Icon;

const WINDOW: Size = Size::new(1000.0, 700.0);
const CHIP_GAP: f32 = 4.0;

pub(super) fn icons(browser: &Browser, icon: Icon) -> Vec<Rectangle> {
    let id = icon.id();
    collect(browser, move |candidate| candidate.id() == Some(&id))
}

pub(super) fn click_icon(browser: &Browser, icon: Icon) -> Vec<Message> {
    let found = icons(browser, icon);
    let place = found
        .last()
        .unwrap_or_else(|| panic!("找得到圖示 {icon:?}"));
    click_at(browser, place.center())
}

pub(super) fn removable_chip(browser: &Browser, name: &str) -> Option<Rectangle> {
    let closes = icons(browser, Icon::Close);
    collect(
        browser,
        |candidate| matches!(candidate, Candidate::Text { content, .. } if *content == name),
    )
    .into_iter()
    .find(|text| {
        closes.iter().any(|close| {
            (close.x - text.x - text.width - CHIP_GAP).abs() < 1.0
                && (close.center_y() - text.center_y()).abs() < 1.0
        })
    })
}

pub(super) fn click_at(browser: &Browser, at: Point) -> Vec<Message> {
    let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
    ui.point_at(at);
    let _ = ui.simulate([
        Event::Mouse(mouse::Event::CursorMoved { position: at }),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
    ]);
    ui.into_messages().collect()
}

fn collect(
    browser: &Browser,
    wanted: impl Fn(&Candidate<'_>) -> bool + Send + Sync,
) -> Vec<Rectangle> {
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

pub(super) fn mentions(browser: &Browser, part: &str) -> bool {
    !collect(
        browser,
        |candidate| matches!(candidate, Candidate::Text { content, .. } if content.contains(part)),
    )
    .is_empty()
}
