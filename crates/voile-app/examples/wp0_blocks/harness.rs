use std::time::{Duration, Instant};

use iced::widget::Id;
use iced::{Pixels, Point, Size, Theme};
use iced_test::core::renderer::{Headless, Style};
use iced_test::core::widget::operation::focusable;
use iced_test::core::{Color, Event, clipboard, mouse};
use iced_test::futures::futures::executor::block_on;
use iced_test::runtime::user_interface::{Cache, State, UserInterface};

use crate::{App, DEFAULT_FONT, Message};

pub const WINDOW: Size = Size::new(1000.0, 800.0);

pub struct Frame {
    pub layout: Duration,
    pub draw: Duration,
    pub state: Option<State>,
}

pub struct Harness {
    renderer: iced::Renderer,
    cache: Cache,
}

impl Harness {
    pub fn new() -> Self {
        let renderer = block_on(iced::Renderer::new(DEFAULT_FONT, Pixels(16.0), None))
            .expect("可建立無視窗渲染器");
        Self {
            renderer,
            cache: Cache::new(),
        }
    }

    fn build<'a>(&mut self, app: &'a App) -> UserInterface<'a, Message, Theme, iced::Renderer> {
        UserInterface::build(
            app.view(),
            WINDOW,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        )
    }

    pub fn frame(&mut self, app: &App, events: &[Event]) -> Frame {
        let cursor = mouse::Cursor::Available(Point::new(500.0, 400.0));
        let started = Instant::now();
        let mut ui = self.build(app);
        let layout = started.elapsed();
        let state = (!events.is_empty()).then(|| {
            let mut messages = Vec::new();
            let (state, _) = ui.update(
                events,
                cursor,
                &mut self.renderer,
                &mut clipboard::Null,
                &mut messages,
            );
            state
        });
        let started = Instant::now();
        let style = Style {
            text_color: Color::BLACK,
        };
        ui.draw(&mut self.renderer, &Theme::Light, &style, cursor);
        let draw = started.elapsed();
        self.cache = ui.into_cache();
        Frame {
            layout,
            draw,
            state,
        }
    }

    pub fn focus(&mut self, app: &App, id: &'static str) {
        let mut ui = self.build(app);
        ui.operate(&self.renderer, &mut focusable::focus::<()>(Id::from(id)));
        self.cache = ui.into_cache();
    }
}
