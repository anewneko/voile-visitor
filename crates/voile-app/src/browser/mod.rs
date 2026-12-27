mod artwork;
mod batch;
mod bookmarks;
mod chrome;
mod closing;
mod comparing;
mod completion;
mod copying;
mod create;
mod delete;
mod dialog;
mod disk;
mod drafting;
mod escape;
mod find;
mod forgetting;
mod icon;
mod imaging;
mod input;
mod instance;
mod label;
mod library;
mod links;
mod loading;
mod lock;
mod marking;
mod menu;
mod middle_click;
pub(crate) mod mode;
mod navigation;
mod observing;
mod organize;
mod outline;
mod rename;
mod saving;
mod screen;
mod search;
mod selection;
mod session;
mod session_store;
mod settings;
mod sidebar;
mod split;
mod status;
mod tab;
mod tab_menu;
mod tabs;
mod tagging;
mod timer;
mod update;
mod view;
mod watching;
mod zoom;

#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use iced::widget::Id;
use iced::{Subscription, Task, Theme, keyboard, window};
use voile_core::delete::{Recycle, RecycleError, recycle};
use voile_core::draft::DraftStore;
use voile_core::language::Language;
use voile_core::link::HistoryEntry;
use voile_core::preferences::{PreferenceStore, Preferences};
use voile_core::session::SessionStore;

use crate::i18n::{self, Phrase, window as words};
use crate::render::{self, PageLayout};
use crate::{conflict, editor};
use session::{Resume, SessionMessage, SessionState};
use tab::{Tab, TabId};

const APP_NAME: &str = "Voile Visitor";
const JAPANESE_NAME: &str = "ヴワルビジター";
const DRAFT_DELAY: Duration = Duration::from_secs(1);

pub(crate) fn run(paths: Vec<PathBuf>) -> iced::Result {
    settings::apply_saved_language();
    let lock = match instance::launch(&paths) {
        instance::Launch::Window(lock) => lock,
        instance::Launch::HandedOver => return Ok(()),
    };
    let requests = lock.as_ref().map(|lock| lock.requests().to_path_buf());
    let fonts_loaded = render::load_fonts();
    render::follow_language(i18n::language());
    let resume = Resume::load(SessionStore::in_config_dir());
    let window = window::Settings {
        icon: icon::window_icon(),
        ..resume.window_settings()
    };
    let result = iced::application(
        move || {
            let (mut browser, task) =
                Browser::boot(&paths, DraftStore::in_config_dir(), resume.clone());
            browser.requests.clone_from(&requests);
            browser.follow_language = render::follow_language;
            browser.libraries = library::Libraries::load();
            browser.load_bookmarks();
            browser.load_preferences();
            browser.recycle = recycle;
            if !fonts_loaded {
                browser.status = Some(words::Notice::FontFallback.into());
            }
            let searched = browser.refresh_search();
            let tagged = browser.refresh_tags();
            let tree = browser.refresh_tree();
            let outlined = browser.refresh_outline();
            (
                browser,
                Task::batch([task, searched, tagged, tree, outlined]),
            )
        },
        Browser::update,
        Browser::view,
    )
    .title(Browser::title)
    .theme(Browser::theme)
    .subscription(Browser::subscription)
    .default_font(iced::Font::DEFAULT)
    .window(window)
    .run();
    drop(lock);
    result
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "各旗標彼此獨立（主題、中鍵、阻擋關閉、⋯ 選單），不是狀態機"
)]
pub(crate) struct Browser {
    tabs: Vec<Tab>,
    active: Option<TabId>,
    split: Option<split::Split>,
    previous: Option<TabId>,
    next_id: u64,
    next_serial: u64,
    address: String,
    status: Option<Phrase>,
    status_timer: status::StatusTimer,
    copied_timer: copying::CopiedTimer,
    dark: bool,
    modifiers: keyboard::Modifiers,
    middle_click: bool,
    dragging: Option<TabId>,
    drafts: Option<DraftStore>,
    draft_delay: Duration,
    draft_pending: Option<Instant>,
    waiting_drafts: Vec<PathBuf>,
    exit_blocked: bool,
    drafts_listed: u64,
    exiting: bool,
    disk: disk::Disk,
    deferred: Vec<Task<Message>>,
    waiting: Vec<drafting::Waiting>,
    creating: Option<PathBuf>,
    session: SessionState,
    requests: Option<PathBuf>,
    libraries: library::Libraries,
    searches: search::Searches,
    links: links::Links,
    tagging: tagging::Tagging,
    bookmarks: bookmarks::Bookmarks,
    sidebar: sidebar::Sidebar,
    outline: Option<outline::OutlinePage>,
    menu: bool,
    highlight: Option<usize>,
    tab_menu: tab_menu::TabMenu,
    dialog: Option<dialog::Dialog>,
    preferences: Preferences,
    preference_store: Option<PreferenceStore>,
    images: imaging::Images,
    zooming: zoom::Zooming,
    organizer: organize::Organizer,
    completion: completion::Completion,
    marking: marking::Marking,
    recycle: Recycle,
    follow_language: fn(Language),
    resting: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Message {
    Page(render::Message),
    Editor(editor::Message),
    UndoKey { redo: bool },
    CopyKey,
    SelectAllKey,
    MiddleClick(bool),
    ModifiersChanged(keyboard::Modifiers),
    Back,
    Forward,
    Reload,
    AddressChanged(String),
    AddressSubmitted,
    FocusAddress,
    OpenDialog,
    NewTab,
    FilesChosen(Vec<PathBuf>),
    FileDropped(PathBuf),
    TabPressed(TabId),
    TabHovered(TabId),
    DragEnded,
    CloseTab(TabId),
    CloseActiveTab,
    CloseTabs(Vec<TabId>),
    CycleTab { forward: bool },
    ToggleTheme,
    Remember(TabId, Option<PageLayout>),
    Go(Go),
    ExternalOpened(String, Result<(), Phrase>),
    Save,
    Prompt(TabId, conflict::Choice),
    Escape,
    EscapeFrom { editor: bool },
    DraftDue,
    Stored(drafting::Stored),
    Loading(loading::LoadMessage),
    CloseRequested,
    Session(SessionMessage),
    Watch(watching::Event),
    HandedOver(Vec<PathBuf>),
    Library(library::LibraryMessage),
    Search(search::SearchMessage),
    StatusExpired(u64),
    CopyExpired(u64),
    ToggleLock,
    SetMode(mode::Mode),
    Links(links::LinkMessage),
    Tagging(tagging::TagMessage),
    Bookmarks(bookmarks::BookmarkMessage),
    Sidebar(sidebar::SidebarMessage),
    Shortcut(Box<Message>),
    Menu(menu::MenuMessage),
    TabMenu(tab_menu::TabMenuMessage),
    Settings(settings::SettingsMessage),
    CloseDialog,
    Find(find::FindMessage),
    Images(imaging::ImageMessage),
    Outline(outline::OutlineMessage),
    Zoom(zoom::ZoomMessage),
    Organize(organize::OrganizeMessage),
    Completion(completion::CompletionMessage),
    Create(create::CreateMessage),
    Rename(rename::RenameMessage),
    Delete(delete::DeleteMessage),
    Mark(marking::MarkMessage),
    Split(split::SplitMessage),
    On(TabId, Box<Message>),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Go {
    Push(HistoryEntry),
    PushAt(HistoryEntry, usize),
    Back,
    Forward,
    Reload,
    Activate(TabId),
}

impl Browser {
    pub(crate) fn boot(
        paths: &[PathBuf],
        drafts: Option<DraftStore>,
        resume: Resume,
    ) -> (Self, Task<Message>) {
        let mut browser = Self {
            session: SessionState::new(&resume),
            drafts,
            draft_delay: DRAFT_DELAY,
            draft_pending: None,
            waiting_drafts: Vec::new(),
            exit_blocked: false,
            drafts_listed: 0,
            exiting: false,
            disk: disk::Disk::new(),
            deferred: Vec::new(),
            waiting: Vec::new(),
            creating: None,
            tabs: Vec::new(),
            active: None,
            split: None,
            previous: None,
            next_id: 0,
            next_serial: 0,
            address: String::new(),
            status: None,
            status_timer: status::StatusTimer::default(),
            copied_timer: copying::CopiedTimer::default(),
            dark: false,
            modifiers: keyboard::Modifiers::default(),
            middle_click: false,
            dragging: None,
            requests: None,
            libraries: library::Libraries::default(),
            searches: search::Searches::default(),
            links: links::Links::default(),
            tagging: tagging::Tagging::default(),
            bookmarks: bookmarks::Bookmarks::default(),
            sidebar: sidebar::Sidebar::default(),
            outline: None,
            menu: false,
            highlight: None,
            tab_menu: tab_menu::TabMenu::default(),
            dialog: None,
            preferences: Preferences::default(),
            preference_store: None,
            images: imaging::Images::default(),
            zooming: zoom::Zooming::default(),
            organizer: organize::Organizer::default(),
            completion: completion::Completion::default(),
            marking: marking::Marking::default(),
            recycle: |_| Err(RecycleError::Unsupported),
            follow_language: |_| {},
            resting: None,
        };
        let task = browser.start(paths, resume);
        browser.refresh_waiting_drafts();
        browser.disk.limit_patience(disk::PATIENCE);
        let deferred = browser.take_deferred();
        (browser, Task::batch([task, deferred]))
    }

    pub(crate) fn title(&self) -> String {
        match self.active_tab() {
            Some(tab) => format!("{} — {APP_NAME}", self.marked_label(tab)),
            None => APP_NAME.to_owned(),
        }
    }

    pub(crate) fn theme(&self) -> Theme {
        crate::theme::theme(self.dark)
    }

    pub(crate) fn subscription(&self) -> Subscription<Message> {
        let activity = if self.session.wants_activity() {
            iced::event::listen_with(input::to_activity)
        } else {
            Subscription::none()
        };
        Subscription::batch([
            iced::event::listen_with(input::to_message),
            activity,
            window::close_requests().map(|_| Message::CloseRequested),
            self.watch_subscription(),
            self.handoff_subscription(),
            self.library_subscription(),
            self.created_subscription(),
            self.image_subscription(),
        ])
    }

    fn address_id() -> Id {
        Id::new("browser-address")
    }

    fn active_tab(&self) -> Option<&Tab> {
        let active = self.active?;
        self.tabs.iter().find(|tab| tab.id == active)
    }

    fn active_tab_mut(&mut self) -> Option<&mut Tab> {
        let active = self.active?;
        self.tabs.iter_mut().find(|tab| tab.id == active)
    }

    fn tab(&self, id: TabId) -> Option<&Tab> {
        self.tabs.iter().find(|tab| tab.id == id)
    }

    fn tab_mut(&mut self, id: TabId) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|tab| tab.id == id)
    }

    fn tab_index(&self, id: TabId) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.id == id)
    }

    fn new_tab_id(&mut self) -> TabId {
        self.next_id += 1;
        TabId(self.next_id)
    }

    fn new_serial(&mut self) -> u64 {
        self.next_serial += 1;
        self.next_serial
    }
}
