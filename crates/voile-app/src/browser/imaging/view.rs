use iced::widget::{column, container, responsive, row, text, tooltip};
use iced::{Center, Element, Fill, Shrink};

use super::super::settings::SettingsMessage;
use super::super::tab::Tab;
use super::super::view::{BAR_TEXT_SIZE, faded_text, hint};
use super::super::{Browser, Message};
use super::ImageMessage;
use crate::i18n::images as words;
use crate::theme::{self, Kind, Shape};

const ONE_LINE_WIDTH: f32 = 600.0;

impl Browser {
    #[cfg(test)]
    pub(in crate::browser) fn image_bar(&self) -> Option<Element<'_, Message>> {
        self.image_bar_of(self.active_tab()?)
    }

    pub(in crate::browser) fn image_bar_of(&self, tab: &Tab) -> Option<Element<'_, Message>> {
        let count = tab.content.loaded()?.page.blocked_count();
        if count == 0 {
            return None;
        }
        let hosts: Vec<_> = self.blocked_hosts(tab.id).into_iter().collect();
        let stacked = self.split.is_some();
        let bar =
            responsive(move |size| bar(count, &hosts, stacked || size.width < ONE_LINE_WIDTH))
                .height(Shrink);
        Some(container(bar).padding([4, 24]).width(Fill).into())
    }
}

fn bar<'a>(count: usize, hosts: &[String], stacked: bool) -> Element<'a, Message> {
    let note = text(words::Bar::Blocked { count })
        .size(BAR_TEXT_SIZE)
        .style(faded_text);
    let load = theme::button(words::Bar::Load, Shape::Small, Kind::Secondary)
        .on_press(Message::Images(ImageMessage::LoadAll));
    let mut actions = row![].spacing(8).align_y(Center);
    if let (1, Some(host)) = (hosts.len(), hosts.first()) {
        let trust = theme::button(words::Bar::Trust, Shape::Small, Kind::Text)
            .on_press(Message::Settings(SettingsMessage::TrustHost(host.clone())));
        let tip = words::Bar::TrustNote { host: host.clone() };
        actions = actions.push(tooltip(trust, hint(tip), tooltip::Position::Bottom));
    }
    let actions = actions.push(tooltip(
        load,
        hint(words::Bar::LoadNote),
        tooltip::Position::Bottom,
    ));
    let note = container(note).width(Fill);
    if stacked {
        column![note, actions.wrap().vertical_spacing(4)]
            .spacing(4)
            .into()
    } else {
        row![note, actions].spacing(8).align_y(Center).into()
    }
}
