use std::path::PathBuf;
use std::time::{Duration, Instant};

use iced::widget::operation;
use iced::{Point, Size, Task, window};
use voile_core::session::{
    CursorPlace, Session, SessionStore, TabState, ViewPlace, WindowState, WindowTracker,
};

use super::drafting::{Stored, done};
use super::loading::Arrival;
use super::mode::Mode;
use super::screen;
use super::split::{Layouts, Split};
use super::tab::{Tab, TabId};
use super::timer::after;
use super::{Browser, Message};
use crate::editor::EDITOR_ID;
use crate::i18n::Phrase;
use crate::i18n::window::Notice;
use crate::render::PageLayout;

pub(crate) const DEFAULT_WINDOW: (f32, f32) = (1100.0, 850.0);
const SESSION_DELAY: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SessionMessage {
    Activity,
    WindowMoved(Point),
    WindowResized(Size),
    WindowQueried(Option<(bool, Option<Point>)>),
    Due,
    Captured { layouts: Layouts, exiting: bool },
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Resume {
    pub(crate) store: Option<SessionStore>,
    pub(crate) previous: Session,
    pub(crate) problem: Option<Phrase>,
}

impl Resume {
    pub(crate) fn load(store: Option<SessionStore>) -> Self {
        let (previous, problem) = match store.as_ref().map(SessionStore::load) {
            Some(Ok(Some(session))) => (session, None),
            Some(Err(error)) => (
                Session::default(),
                Some(
                    Notice::SessionUnreadable {
                        error: error.into(),
                    }
                    .into(),
                ),
            ),
            Some(Ok(None)) | None => (Session::default(), None),
        };
        Self {
            store,
            previous,
            problem,
        }
    }

    fn window(&self) -> Option<WindowState> {
        self.previous
            .window
            .map(|state| state.sanitized(DEFAULT_WINDOW))
    }

    pub(crate) fn window_settings(&self) -> window::Settings {
        let state = self.window();
        let position = state
            .and_then(|state| state.position)
            .map_or(window::Position::Default, |(x, y)| {
                window::Position::Specific(Point::new(x, y))
            });
        window::Settings {
            size: state.map_or(Size::from(DEFAULT_WINDOW), |state| {
                Size::new(state.width, state.height)
            }),
            position,
            maximized: state.is_some_and(|state| state.maximized),
            exit_on_close_request: false,
            ..window::Settings::default()
        }
    }
}

pub(super) struct SessionState {
    store: Option<SessionStore>,
    pub(super) delay: Duration,
    pending: Option<Instant>,
    written: Vec<u8>,
    failed: bool,
    writing: bool,
    next: Option<Vec<u8>>,
    window: WindowTracker,
    pub(super) pinned: Option<TabId>,
    screen_checked: bool,
}

impl SessionState {
    pub(super) fn new(resume: &Resume) -> Self {
        Self {
            store: resume.store.clone(),
            delay: SESSION_DELAY,
            pending: None,
            written: Vec::new(),
            failed: false,
            writing: false,
            next: None,
            window: WindowTracker::new(resume.window()),
            pinned: None,
            screen_checked: false,
        }
    }

    pub(super) fn unpin(&mut self) {
        self.pinned = None;
    }

    pub(super) fn is_writing(&self) -> bool {
        self.writing
    }

    pub(super) fn wants_activity(&self) -> bool {
        self.pinned.is_some() || self.pending.is_none()
    }
}

impl Browser {
    pub(super) fn start(&mut self, paths: &[PathBuf], resume: Resume) -> Task<Message> {
        let focus = self.restore_session(resume.previous);
        match self.place_paths(paths) {
            Some(id) if self.is_shown(id) && self.active != Some(id) => {
                let _ = self.focus_other();
            }
            Some(id) => self.active = Some(id),
            None => {}
        }
        if let Some(problem) = resume.problem {
            self.status = Some(problem);
        }
        self.session.pinned = self.active;
        let shown = self.show_active(true);
        let other = self
            .split
            .map_or_else(Task::none, |split| self.restore_tab(split.other));
        self.sync_source();
        Task::batch([focus, shown, other])
    }

    fn restore_session(&mut self, previous: Session) -> Task<Message> {
        self.dark = previous.dark;
        self.zooming = super::zoom::Zooming::restore(previous.zoom);
        self.links.collapsed = previous.backlinks_collapsed;
        self.sidebar = super::sidebar::Sidebar::restore(previous.sidebar.clone());
        let active = previous.active_index();
        let split = previous.valid_split();
        let mut focus = Task::none();
        for (index, state) in previous.tabs.into_iter().enumerate() {
            let id = self.new_tab_id();
            let serial = self.new_serial();
            let mut tab = Tab::waiting(id, state.history, serial);
            tab.mode = Mode::stored(state.locked, state.source);
            let mode = tab.mode;
            let _ = self.load_new_tab(tab, self.tabs.len(), Arrival::Plain);
            let cursor = state.cursor.as_ref().filter(|_| mode != Mode::Locked);
            let resumed = self.relocate(id, state.view.as_ref(), cursor);
            if active == Some(index) {
                focus = resumed;
            }
        }
        let shown = active.or((!self.tabs.is_empty()).then_some(0));
        self.active = shown.map(|index| self.tabs[index].id);
        self.split = split
            .zip(active)
            .map(|(split, active)| Split::restored(split, active, |index| self.tabs[index].id));
        self.restore_search(previous.search);
        self.restore_outline(previous.outline);
        focus
    }

    fn relocate(
        &mut self,
        id: TabId,
        view: Option<&ViewPlace>,
        cursor: Option<&CursorPlace>,
    ) -> Task<Message> {
        let Some(Tab {
            history,
            content,
            mode,
            ..
        }) = self.tabs.iter_mut().find(|tab| tab.id == id)
        else {
            return Task::none();
        };
        let Some(loaded) = content.loaded_mut() else {
            return Task::none();
        };
        if let Some(position) = view.and_then(|view| view.locate(&loaded.document)) {
            history.current_mut().position = Some(position);
        }
        let offset = cursor
            .filter(|_| loaded.prompt.is_none())
            .and_then(|cursor| match mode {
                Mode::Source => cursor.locate_exactly(&loaded.document),
                _ => cursor.locate(&loaded.document),
            });
        match offset {
            Some(offset) if *mode == Mode::Source => {
                loaded.editor.open_whole(&loaded.document, offset, true);
                operation::focus(EDITOR_ID)
            }
            Some(offset) => loaded
                .editor
                .resume(&loaded.document, &loaded.page, offset)
                .map(Message::Editor),
            None => Task::none(),
        }
    }

    pub(super) fn session(&mut self, message: SessionMessage) -> Task<Message> {
        match message {
            SessionMessage::Activity => {
                self.session.unpin();
                self.schedule_session()
            }
            SessionMessage::WindowMoved(at) => {
                self.session.window.moved(at.x, at.y);
                Task::batch([query_window(), self.schedule_session()])
            }
            SessionMessage::WindowResized(size) => {
                self.session.window.resized(size.width, size.height);
                let pinned = self.reapply_pinned();
                let rescue = if self.session.screen_checked {
                    Task::none()
                } else {
                    self.session.screen_checked = true;
                    screen::keep_on_screen()
                };
                Task::batch([rescue, pinned, query_window(), self.schedule_session()])
            }
            SessionMessage::WindowQueried(queried) => {
                if let Some((maximized, position)) = queried {
                    if let Some(at) = position.filter(|_| !maximized) {
                        self.session.window.moved(at.x, at.y);
                    }
                    self.session.window.settle(maximized);
                }
                self.schedule_session()
            }
            SessionMessage::Due => self.session_due(),
            SessionMessage::Captured { layouts, exiting } => {
                self.keep_session(&layouts);
                if exiting {
                    self.saving(&Message::CloseRequested)
                } else {
                    Task::none()
                }
            }
        }
    }

    pub(super) fn schedule_session(&mut self) -> Task<Message> {
        if self.session.store.is_none() {
            return Task::none();
        }
        if self.session.pending.replace(Instant::now()).is_some() {
            Task::none()
        } else {
            after(self.session.delay, Message::Session(SessionMessage::Due))
        }
    }

    fn session_due(&mut self) -> Task<Message> {
        let Some(at) = self.session.pending else {
            return Task::none();
        };
        let elapsed = at.elapsed();
        if elapsed < self.session.delay {
            let rest = self.session.delay.saturating_sub(elapsed);
            return after(rest, Message::Session(SessionMessage::Due));
        }
        self.session.pending = None;
        let pinned = self.reapply_pinned();
        Task::batch([pinned, self.capture_session(false)])
    }

    fn reapply_pinned(&mut self) -> Task<Message> {
        match self.session.pinned {
            Some(id) if self.active == Some(id) => {
                let shown = self.shown_tabs();
                Task::batch(shown.into_iter().map(|id| self.refresh_shown(id)))
            }
            _ => Task::none(),
        }
    }

    pub(super) fn capture_session(&self, exiting: bool) -> Task<Message> {
        let captured =
            move |layouts| Message::Session(SessionMessage::Captured { layouts, exiting });
        if self.session.store.is_some() {
            self.measure_shown().map(captured)
        } else {
            Task::done(captured(Layouts::new()))
        }
    }

    fn keep_session(&mut self, layouts: &[(TabId, PageLayout)]) {
        if self.session.store.is_none() {
            return;
        }
        if self.session.pinned.is_none() {
            for (id, layout) in layouts {
                self.remember(*id, Some(layout));
            }
        }
        let bytes = SessionStore::encode(&self.snapshot());
        if self.session.writing {
            self.session.next = Some(bytes);
        } else {
            self.write_session(bytes);
        }
    }

    fn write_session(&mut self, bytes: Vec<u8>) {
        if bytes == self.session.written {
            return;
        }
        let Some(store) = self.session.store.clone() else {
            return;
        };
        self.session.writing = true;
        let file = store.file().to_path_buf();
        let written = bytes.clone();
        let task = self.disk.write(
            &file,
            move || store.write(&bytes).map_err(Phrase::from),
            |result| Message::Stored(Stored::Session(written, done(result))),
        );
        self.defer(task);
    }

    pub(super) fn session_written(&mut self, bytes: Vec<u8>, result: Result<(), Phrase>) {
        self.session.writing = false;
        match result {
            Ok(()) => {
                self.session.written = bytes;
                self.session.failed = false;
            }
            Err(error) => {
                if !self.session.failed {
                    self.status = Some(error);
                }
                self.session.failed = true;
            }
        }
        if let Some(next) = self.session.next.take() {
            self.write_session(next);
        }
    }

    pub(super) fn snapshot(&self) -> Session {
        Session {
            window: self.session.window.state(),
            tabs: self.tabs.iter().map(tab_state).collect(),
            active: self.active.and_then(|id| self.tab_index(id)),
            dark: self.dark,
            search: self.search_state(),
            backlinks_collapsed: self.links.collapsed,
            sidebar: self.sidebar.state(),
            outline: self.outline_state(),
            zoom: self.zooming.stored(),
            split: self.split_state(),
        }
    }
}

fn tab_state(tab: &Tab) -> TabState {
    let loaded = tab.content.loaded();
    let position = tab.history.current().position;
    TabState {
        history: tab.history.clone(),
        view: loaded
            .zip(position)
            .and_then(|(loaded, position)| ViewPlace::capture(&loaded.document, position)),
        cursor: loaded
            .and_then(|loaded| CursorPlace::capture(&loaded.document, loaded.editor.cursor()?)),
        locked: tab.mode == Mode::Locked,
        source: tab.mode == Mode::Source,
    }
}

fn query_window() -> Task<Message> {
    window::latest()
        .then(|id| match id {
            Some(id) => window::is_minimized(id).then(move |minimized| {
                if minimized == Some(true) {
                    return Task::done(None);
                }
                window::is_maximized(id).then(move |maximized| {
                    window::position(id).map(move |position| Some((maximized, position)))
                })
            }),
            None => Task::done(None),
        })
        .map(|queried| Message::Session(SessionMessage::WindowQueried(queried)))
}
