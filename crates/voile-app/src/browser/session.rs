use std::path::PathBuf;
use std::time::{Duration, Instant};

use iced::{Point, Size, Task, window};
use voile_core::session::{
    CursorPlace, Session, SessionStore, TabState, ViewPlace, WindowState, WindowTracker,
};

use super::screen;
use super::tab::{Tab, TabId};
use super::timer::after;
use super::{Browser, Message};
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
    Captured {
        tab: Option<TabId>,
        layout: Option<PageLayout>,
        exiting: bool,
    },
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Resume {
    pub(crate) store: Option<SessionStore>,
    pub(crate) previous: Session,
    pub(crate) problem: Option<String>,
}

impl Resume {
    pub(crate) fn load(store: Option<SessionStore>) -> Self {
        let (previous, problem) = match store.as_ref().map(SessionStore::load) {
            Some(Ok(Some(session))) => (session, None),
            Some(Err(error)) => (
                Session::default(),
                Some(format!("上次的瀏覽狀態無法讀取，以空白狀態開啟。{error}")),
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
            window: WindowTracker::new(resume.window()),
            pinned: None,
            screen_checked: false,
        }
    }

    pub(super) fn unpin(&mut self) {
        self.pinned = None;
    }

    pub(super) fn wants_activity(&self) -> bool {
        self.pinned.is_some() || self.pending.is_none()
    }
}

impl Browser {
    pub(super) fn start(&mut self, paths: &[PathBuf], resume: Resume) -> Task<Message> {
        let focus = self.restore_session(resume.previous);
        if let Some(id) = self.place_paths(paths) {
            self.active = Some(id);
        }
        if let Some(problem) = resume.problem {
            self.status = Some(problem);
        }
        self.session.pinned = self.active;
        Task::batch([focus, self.show_active(true)])
    }

    fn restore_session(&mut self, previous: Session) -> Task<Message> {
        self.dark = previous.dark;
        self.zooming = super::zoom::Zooming::restore(previous.zoom);
        self.links.collapsed = previous.backlinks_collapsed;
        self.sidebar = super::sidebar::Sidebar::restore(previous.sidebar.clone());
        let active = previous.active_index();
        let theme = self.theme();
        let mut focus = Task::none();
        for (index, state) in previous.tabs.into_iter().enumerate() {
            let id = self.new_tab_id();
            let serial = self.new_serial();
            let mut tab = Tab::with_history(id, state.history, &theme, serial);
            tab.locked = state.locked;
            self.tabs.push(tab);
            self.recover(id);
            let cursor = state.cursor.as_ref().filter(|_| !state.locked);
            let resumed = self.relocate(id, state.view.as_ref(), cursor);
            if active == Some(index) {
                focus = resumed;
            }
        }
        let shown = active.or((!self.tabs.is_empty()).then_some(0));
        self.active = shown.map(|index| self.tabs[index].id);
        self.restore_special_tabs(
            previous.library,
            previous.search,
            previous.bookmarks,
            previous.outline,
        );
        focus
    }

    fn relocate(
        &mut self,
        id: TabId,
        view: Option<&ViewPlace>,
        cursor: Option<&CursorPlace>,
    ) -> Task<Message> {
        let Some(Tab {
            history, content, ..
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
            .and_then(|cursor| cursor.locate(&loaded.document));
        match offset {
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
            SessionMessage::Captured {
                tab,
                layout,
                exiting,
            } => {
                self.keep_session(tab, layout.as_ref());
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
            Some(id) if self.active == Some(id) => self.show_active(false),
            _ => Task::none(),
        }
    }

    pub(super) fn capture_session(&self, exiting: bool) -> Task<Message> {
        let tab = self
            .active_tab()
            .filter(|_| self.session.store.is_some())
            .and_then(|tab| Some((tab.id, tab.content.loaded()?)));
        let id = tab.map(|(id, _)| id);
        let captured = move |layout| {
            Message::Session(SessionMessage::Captured {
                tab: id,
                layout,
                exiting,
            })
        };
        match tab {
            Some((_, loaded)) => loaded
                .page
                .measure()
                .collect()
                .map(move |layouts| captured(layouts.into_iter().next())),
            None => Task::done(captured(None)),
        }
    }

    fn keep_session(&mut self, tab: Option<TabId>, layout: Option<&PageLayout>) {
        if self.session.store.is_none() {
            return;
        }
        if let Some(id) = tab
            && self.session.pinned.is_none()
        {
            self.remember(id, layout);
        }
        let bytes = SessionStore::encode(&self.snapshot());
        if bytes == self.session.written {
            return;
        }
        let Some(store) = &self.session.store else {
            return;
        };
        match store.write(&bytes) {
            Ok(()) => {
                self.session.written = bytes;
                self.session.failed = false;
            }
            Err(error) => {
                if !self.session.failed {
                    self.status = Some(error.to_string());
                }
                self.session.failed = true;
            }
        }
    }

    pub(super) fn snapshot(&self) -> Session {
        let documents: Vec<&Tab> = self.tabs.iter().filter(|tab| tab.keeps_history()).collect();
        Session {
            window: self.session.window.state(),
            tabs: documents.iter().map(|tab| tab_state(tab)).collect(),
            active: self
                .active
                .and_then(|id| documents.iter().position(|tab| tab.id == id)),
            dark: self.dark,
            library: self.library_tab_state(),
            search: self.search_tab_state(),
            backlinks_collapsed: self.links.collapsed,
            bookmarks: self.bookmark_tab_state(),
            sidebar: self.sidebar.state(),
            outline: self.outline_tab_state(),
            zoom: self.zooming.stored(),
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
        locked: tab.locked,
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
