use iced::widget::text::IntoFragment;
use iced::widget::{
    Column, column, container, keyed_column, responsive, row, scrollable, stack, text, text_input,
    tooltip,
};
use iced::{Center, Element, Fill, Right, Shrink, Theme, padding};
use voile_core::link::History;

use super::create::CreateMessage;
use super::find;
use super::loading::waiting_view;
use super::middle_click::middle_click;
use super::mode::Mode;
use super::settings::{Section, SettingsMessage};
use super::tab::{Content, Tab};
use super::{APP_NAME, Browser, JAPANESE_NAME, Message, artwork, zoom};
use crate::i18n::settings::About;
use crate::i18n::window::{Bar, Problem, Welcome};
pub(super) use crate::theme::hint;
use crate::theme::{self, Icon, IconShape, Kind, Shape};
use crate::{conflict, editor, render};

pub(super) const BAR_TEXT_SIZE: f32 = 14.0;
const BARS_TOP: f32 = 8.0;
const WELCOME_PADDING: f32 = 24.0;
const LOGO_CLEARANCE: f32 = 14.0;
pub(super) const LOGO_ID: &str = "welcome-logo";
pub(super) const WELCOME_ID: &str = "welcome";
pub(super) const WELCOME_PAGE_ID: &str = "welcome-page";

impl Browser {
    pub(crate) fn view(&self) -> Element<'_, Message> {
        let reading = container(self.reading_area())
            .width(Fill)
            .height(Fill)
            .style(theme::style::reading);
        let reading = zoom::wheel(reading, self.modifiers.command());
        let mut workspace = row![];
        if self.sidebar.is_shown() {
            workspace = workspace.push(self.sidebar_view());
        }
        let workspace = workspace.push(reading).height(Fill);
        let layout = column![self.tab_bar(), self.toolbar(), workspace, self.status_bar()];
        let window = container(layout.width(Fill).height(Fill)).style(theme::style::window);
        let mut layers = stack![window].width(Fill).height(Fill);
        if let Some(dialog) = self.dialog_view() {
            layers = layers.push(dialog);
        }
        self.with_tree_focus(layers)
    }

    fn toolbar(&self) -> Element<'_, Message> {
        let history = self.active_tab().map(Tab::heading_to);
        let can_back = history.is_some_and(History::can_go_back);
        let can_forward = history.is_some_and(History::can_go_forward);
        let address = text_input(&Bar::Address.to_string(), &self.address)
            .id(Self::address_id())
            .on_input(Message::AddressChanged)
            .on_submit(Message::AddressSubmitted)
            .size(BAR_TEXT_SIZE)
            .padding(6)
            .style(theme::style::input);
        let bar = row![
            self.sidebar_button(),
            nav_button(Icon::Back, Bar::Back, can_back.then_some(Message::Back)),
            nav_button(
                Icon::Forward,
                Bar::Forward,
                can_forward.then_some(Message::Forward)
            ),
            self.with_completion(theme::focus_ring(address)),
            self.bookmark_button(),
            self.more_button(),
        ]
        .spacing(6)
        .align_y(Center);
        container(bar).padding([6, 8]).width(Fill).into()
    }

    pub(super) fn reading<'a>(&'a self, tab: &'a Tab, focused: bool) -> Element<'a, Message> {
        if tab.is_slow() {
            return waiting_view(true);
        }
        let mut reading = column![];
        let split = self.split.is_some();
        let finding = split && tab.find.open && tab.content.loaded().is_some();
        let bars: Vec<_> = [
            self.tag_bar(tab),
            self.image_bar_of(tab).filter(|_| tab.mode != Mode::Source),
            finding.then(|| find::half_panel(&tab.find, focused)),
        ]
        .into_iter()
        .flatten()
        .collect();
        if split || !bars.is_empty() {
            let top = if bars.is_empty() { 0.0 } else { BARS_TOP };
            reading = reading.push(Column::with_children(bars).padding(padding::top(top)));
        }
        let reading = reading.push(self.content_of(tab, focused));
        reading.width(Fill).height(Fill).into()
    }

    fn content_of<'a>(&'a self, tab: &'a Tab, focused: bool) -> Element<'a, Message> {
        match &tab.content {
            Content::Page(loaded) => {
                let body = editor::view(
                    &loaded.editor,
                    &loaded.document,
                    &loaded.page,
                    tab.is_locked(),
                    Message::Page,
                    Message::Editor,
                    self.backlinks_footer(tab)
                        .filter(|_| tab.mode != Mode::Source),
                    self.zoom_level(),
                    focused,
                );
                let page = keyed_column([(tab.serial, body)]).height(Fill);
                let page = middle_click(
                    page,
                    Message::MiddleClick(true),
                    Message::MiddleClick(false),
                );
                let page = self.with_context_menu(page.into(), focused);
                let split = self.split.is_some();
                let mut corner = column![].spacing(6).align_x(Right);
                if tab.find.open && !split {
                    corner = corner.push(find::panel(&tab.find, focused));
                }
                let corner = corner.push(Self::mode_switch(tab));
                let corner = container(corner)
                    .width(Fill)
                    .align_x(Right)
                    .padding([8, if split { 12 } else { 24 }]);
                let layers = stack![page, corner].width(Fill).height(Fill);
                if let Some(prompt) = &loaded.prompt {
                    let id = tab.id;
                    return layers
                        .push(
                            conflict::view(prompt, &tab.title(), self.zoom_level(), split)
                                .map(move |choice| Message::Prompt(id, choice)),
                        )
                        .into();
                }
                layers.into()
            }
            Content::Missing { draft: false } => {
                problem(Problem::Missing, Problem::MissingDetail, tab)
            }
            Content::Missing { draft: true } => {
                problem(Problem::Missing, Problem::MissingWithDraft, tab)
            }
            Content::Failed(reason) => problem(Problem::CannotOpen, reason, tab),
            Content::Blank => self.welcome(),
            Content::Waiting => waiting_view(false),
        }
    }
}

fn nav_button<'a>(
    icon: Icon,
    tip: impl IntoFragment<'a>,
    message: Option<Message>,
) -> Element<'a, Message> {
    let button = theme::icon_button(icon, IconShape::Medium, Kind::Icon).on_press_maybe(message);
    tooltip(button, hint(tip), tooltip::Position::Bottom).into()
}

impl Browser {
    pub(super) fn welcome(&self) -> Element<'_, Message> {
        responsive(|size| self.welcome_within(size.width - 2.0 * WELCOME_PADDING)).into()
    }

    fn welcome_within(&self, available: f32) -> Element<'_, Message> {
        let create = theme::button_with(
            Icon::Document,
            Welcome::Create,
            Shape::Large,
            Kind::Secondary,
        )
        .on_press(Message::Create(CreateMessage::Choose));
        let mut body = column![
            column![
                container(artwork::logo(self.dark, available)).id(LOGO_ID),
                text(JAPANESE_NAME).size(13).style(faded_text),
            ]
            .spacing(LOGO_CLEARANCE)
            .align_x(Center),
            text(About::Tagline)
                .size(17)
                .font(render::heading_font())
                .align_x(Center),
            text(Welcome::Help).size(15),
            row![
                theme::button_with(Icon::OpenFile, Welcome::Open, Shape::Large, Kind::Primary)
                    .on_press(Message::OpenDialog),
                tooltip(create, hint(Welcome::CreateTip), tooltip::Position::Bottom),
            ]
            .spacing(12)
            .wrap()
            .vertical_spacing(8)
            .align_x(Center),
        ]
        .spacing(16)
        .align_x(Center);
        let mut sections = column![].spacing(16).max_width(640);
        if !self.waiting_drafts.is_empty() {
            sections = sections.push(self.draft_list());
        }
        body = body.push(sections.push(self.library_summary()));
        let about = theme::button(Welcome::About { app: APP_NAME }, Shape::Small, Kind::Text)
            .on_press(Message::Settings(SettingsMessage::Open(Section::About)));
        body = body.push(about);
        let page = container(body).center_x(Fill).padding(WELCOME_PADDING);
        container(scrollable(page).height(Shrink).id(WELCOME_PAGE_ID))
            .id(WELCOME_ID)
            .center_y(Fill)
            .into()
    }

    fn draft_list(&self) -> Element<'_, Message> {
        let entries = self.waiting_drafts.iter().map(|path| {
            let name = path.file_name().map_or_else(
                || path.display().to_string(),
                |name| name.display().to_string(),
            );
            let label = column![
                theme::user_text(name).size(15),
                theme::user_text(path.display().to_string())
                    .size(12)
                    .style(faded_text),
            ]
            .spacing(2);
            theme::shaped(label, Shape::Menu, Kind::Text)
                .on_press(Message::FilesChosen(vec![path.clone()]))
                .width(Fill)
                .into()
        });
        let list = scrollable(Column::with_children(entries).spacing(2)).height(Shrink);
        column![
            text(Welcome::Drafts).size(18),
            text(Welcome::DraftsNote).size(13).style(faded_text),
            container(list).max_height(320.0),
        ]
        .spacing(8)
        .max_width(640)
        .into()
    }
}

fn problem<'a>(title: Problem, detail: impl IntoFragment<'a>, tab: &Tab) -> Element<'a, Message> {
    let mut actions = row![].spacing(8);
    if tab.history.can_go_back() {
        actions = actions.push(
            theme::button(Problem::GoBack, Shape::Medium, Kind::Primary).on_press(Message::Back),
        );
    }
    actions = actions.push(
        theme::button_with(
            Icon::Reload,
            Problem::Reload,
            Shape::Medium,
            Kind::Secondary,
        )
        .on_press(Message::Reload),
    );
    let body: Column<'a, Message> = column![
        text(title).size(26),
        theme::user_text(tab.path().display().to_string())
            .size(14)
            .style(faded_text),
        theme::user_text(detail).size(15),
        actions,
    ]
    .spacing(14)
    .max_width(720);
    container(body).center(Fill).padding(24).into()
}

pub(super) fn faded_text(theme: &Theme) -> text::Style {
    theme::style::muted(theme)
}
