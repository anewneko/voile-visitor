use iced::widget::container;
use iced::{Element, Event, Length, Pixels, Point, Rectangle, Size, mouse, window};
use iced_test::core::clipboard;
use iced_test::core::input_method::InputMethod;
use iced_test::core::renderer::Headless;
use iced_test::core::time;
use iced_test::futures::futures::executor::block_on;
use iced_test::runtime::user_interface::{Cache, State, UserInterface};

use crate::editor::inline::runs::Look;
use crate::editor::inline::state::{Action, Inline};
use crate::editor::inline::widget::inline_editor;
use crate::render::{Colors, DEFAULT_FONT, Zoom};
use crate::theme;

pub(super) const WINDOW: Size = Size::new(480.0, 400.0);
pub(super) const ORIGIN: Point = Point::new(20.0, 30.0);

pub(super) struct Lab {
    pub inline: Inline,
    pub pending: Option<Point>,
    pub clipboard: Memory,
    renderer: iced::Renderer,
    cache: Cache,
}

#[derive(Default)]
pub(super) struct Memory(pub Option<String>);

impl clipboard::Clipboard for Memory {
    fn read(&self, _kind: clipboard::Kind) -> Option<String> {
        self.0.clone()
    }

    fn write(&mut self, _kind: clipboard::Kind, contents: String) {
        self.0 = Some(contents);
    }
}

fn view(inline: &Inline, pending: Option<Point>) -> Element<'_, Action> {
    let look = Look {
        colors: Colors::from_theme(&theme::theme(true)),
        zoom: Zoom::default(),
        heading: None,
        broken: Vec::new(),
    };
    container(inline_editor(inline, look, pending, |action| action))
        .padding(iced::Padding {
            top: ORIGIN.y,
            left: ORIGIN.x,
            right: 20.0,
            bottom: 0.0,
        })
        .width(Length::Fill)
        .into()
}

impl Lab {
    pub(super) fn new(inline: Inline) -> Self {
        let renderer = block_on(iced::Renderer::new(DEFAULT_FONT, Pixels(16.0), None))
            .expect("可建立無視窗渲染器");
        let mut lab = Self {
            inline,
            pending: None,
            clipboard: Memory::default(),
            renderer,
            cache: Cache::new(),
        };
        lab.events(&[]);
        lab
    }

    pub(super) fn events(&mut self, events: &[Event]) -> (Vec<Action>, Option<Rectangle>) {
        self.events_at(events, mouse::Cursor::Unavailable)
    }

    pub(super) fn events_at(
        &mut self,
        events: &[Event],
        cursor: mouse::Cursor,
    ) -> (Vec<Action>, Option<Rectangle>) {
        let mut ui = UserInterface::build(
            view(&self.inline, self.pending),
            WINDOW,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let mut actions = Vec::new();
        let (state, _) = ui.update(
            events,
            cursor,
            &mut self.renderer,
            &mut self.clipboard,
            &mut actions,
        );
        self.cache = ui.into_cache();
        for action in &actions {
            self.inline.perform(action.clone());
        }
        let ime = match state {
            State::Updated {
                input_method: InputMethod::Enabled { cursor, .. },
                ..
            } => Some(cursor),
            _ => None,
        };
        (actions, ime)
    }

    pub(super) fn click(&mut self, at: Point) -> Vec<Action> {
        let cursor = mouse::Cursor::Available(at);
        let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        let release = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
        let (mut actions, _) = self.events_at(&[press], cursor);
        actions.extend(self.events_at(&[release], cursor).0);
        actions
    }

    pub(super) fn ime_cursor(&mut self) -> Option<Rectangle> {
        let redraw = Event::Window(window::Event::RedrawRequested(time::Instant::now()));
        self.events(&[redraw]).1
    }
}
