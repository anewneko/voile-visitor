use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use iced::futures::channel::mpsc::unbounded;
use iced::widget::{container, space, text};
use iced::{Element, Fill, Task};
use voile_core::disk::{PathKind, path_kind};
use voile_core::document::SourceRange;
use voile_core::draft::{DraftStore, Recovery};
use voile_core::link::{History, HistoryEntry, LinkTarget, ScrollPosition};
use voile_core::watch::same_path;

use super::create::CreateMessage;
use super::disk::Parcel;
use super::drafting::After;
use super::search::in_background;
use super::tab::{Content, Tab, TabId};
use super::view::faded_text;
use super::{Browser, Message};
use crate::conflict::Prompt;
use crate::i18n::Phrase;
use crate::i18n::common::Common;
use crate::i18n::saving::Draft as DraftNotice;
use crate::i18n::window::Reading;

pub(super) const SLOW_AFTER: Duration = Duration::from_millis(200);

pub(crate) struct Loading {
    ticket: u64,
    pub(crate) history: History,
    pub(crate) slow: bool,
    pub(crate) arrival: Arrival,
    touched: Option<u64>,
    pub(crate) stale: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) enum Arrival {
    #[default]
    Plain,
    Offset(usize),
    Hit {
        terms: Vec<String>,
        first: Option<SourceRange>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum LoadMessage {
    Slow(TabId, u64),
    Arrived(TabId, u64, Parcel<Fetched>),
    Probed(Probe, PathKind),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Probe {
    Address {
        input: String,
        target: LinkTarget,
    },
    Document {
        path: PathBuf,
        anchor: Option<String>,
        background: bool,
        listed: bool,
    },
}

pub(crate) struct Fetched {
    content: Content,
    dark: bool,
    draft: Found,
}

enum Found {
    Nothing,
    Restored,
    Obsolete,
    Unreadable(Phrase),
}

impl Browser {
    pub(super) fn loading(&mut self, message: LoadMessage) -> Task<Message> {
        match message {
            LoadMessage::Slow(id, ticket) => {
                let active = self.active == Some(id);
                if let Some(tab) = self.tab_mut(id)
                    && let Some(loading) = tab.loading.as_mut()
                    && loading.ticket == ticket
                {
                    loading.slow = true;
                    if active {
                        self.sync_address();
                    }
                }
                Task::none()
            }
            LoadMessage::Probed(probe, kind) => self.probed(probe, kind),
            LoadMessage::Arrived(id, ticket, parcel) => self.arrived(id, ticket, parcel.take()),
        }
    }

    pub(super) fn probe(&mut self, path: &Path, probe: Probe) -> Task<Message> {
        let asked = path.to_path_buf();
        let receiver = self.disk.fetch(path, move || path_kind(&asked));
        match self.disk.wait(&receiver) {
            Ok(kind) => self.probed(probe, kind),
            Err(RecvTimeoutError::Disconnected) => self.probed(probe, PathKind::Missing),
            Err(RecvTimeoutError::Timeout) => {
                let kind = in_background(move || receiver.recv().unwrap_or(PathKind::Missing));
                Task::perform(kind, move |kind| {
                    let kind = kind.unwrap_or(PathKind::Missing);
                    Message::Loading(LoadMessage::Probed(probe, kind))
                })
            }
        }
    }

    fn probed(&mut self, probe: Probe, kind: PathKind) -> Task<Message> {
        match probe {
            Probe::Address { input, target } => self.submit_target(&input, target, kind),
            Probe::Document {
                path,
                anchor,
                background,
                listed,
            } => self.open_if_present(&path, anchor, background, kind, listed),
        }
    }

    pub(super) fn load(&mut self, id: TabId, history: History, arrival: Arrival) -> Task<Message> {
        let ticket = self.new_serial();
        let theme = self.theme();
        let dark = self.dark;
        let drafts = self.drafts.clone();
        let entry = history.current().clone();
        let Some(tab) = self.tab_mut(id) else {
            return Task::none();
        };
        tab.loading = Some(Loading {
            ticket,
            history,
            slow: false,
            arrival,
            touched: tab.content.loaded().map(|loaded| loaded.touched),
            stale: false,
        });
        if entry.blank {
            let fetched = Fetched {
                content: Content::Blank,
                dark,
                draft: Found::Nothing,
            };
            return self.arrived(id, ticket, Some(fetched));
        }
        let path = entry.path.clone();
        let receiver = self
            .disk
            .fetch(&path, move || fetch(&entry, &theme, dark, drafts.as_ref()));
        match self.disk.wait(&receiver) {
            Ok(fetched) => self.arrived(id, ticket, Some(fetched)),
            Err(RecvTimeoutError::Disconnected) => self.arrived(id, ticket, None),
            Err(RecvTimeoutError::Timeout) => watch_arrival(id, ticket, receiver),
        }
    }

    fn arrived(&mut self, id: TabId, ticket: u64, fetched: Option<Fetched>) -> Task<Message> {
        let theme = self.theme();
        let serial = self.new_serial();
        let Some(tab) = self.tab_mut(id) else {
            return Task::none();
        };
        if tab.loading.as_ref().map(|loading| loading.ticket) != Some(ticket) {
            return Task::none();
        }
        if !tab.is_settled() || tab.outdates_loading() {
            return self.settle(vec![id], After::Load(id));
        }
        let Some(loading) = tab.loading.take() else {
            return Task::none();
        };
        let mut fetched = fetched.unwrap_or_else(|| Fetched {
            content: Content::Failed(Common::NoBackground.into()),
            dark: false,
            draft: Found::Nothing,
        });
        if let Some(loaded) = fetched.content.loaded_mut()
            && fetched.dark != self.dark
        {
            loaded.page.set_theme(&theme);
        }
        let Some(tab) = self.tab_mut(id) else {
            return Task::none();
        };
        tab.history = loading.history;
        tab.content = fetched.content;
        tab.serial = serial;
        let path = tab.path().to_path_buf();
        match fetched.draft {
            Found::Nothing => {}
            Found::Restored => {
                let path = path.display().to_string();
                self.status = Some(DraftNotice::Restored { path }.into());
            }
            Found::Obsolete => self.forget_draft(&path, id, None),
            Found::Unreadable(error) => self.status = Some(error),
        }
        let arrived = self.arrive(id, loading.arrival);
        let shown = self.refresh_shown(id);
        let checked = if loading.stale {
            self.check(&path, 0)
        } else {
            Task::none()
        };
        Task::batch([shown, checked]).chain(arrived)
    }

    fn arrive(&mut self, id: TabId, arrival: Arrival) -> Task<Message> {
        match arrival {
            Arrival::Plain => {}
            Arrival::Offset(offset) => {
                if let Some(tab) = self.tab_mut(id) {
                    tab.place_at(offset);
                }
            }
            Arrival::Hit { terms, first } => self.focus_hit(id, &terms, first),
        }
        let path = self.tab(id).map(|tab| tab.path().to_path_buf());
        match self
            .creating
            .take_if(|created| Some(&*created) == path.as_ref())
        {
            Some(created) => Task::done(Message::Create(CreateMessage::Begin(created))),
            None => Task::none(),
        }
    }

    pub(super) fn load_again(&mut self, id: TabId) -> Task<Message> {
        match self.tab_mut(id).and_then(|tab| tab.loading.take()) {
            Some(loading) => self.load(id, loading.history, loading.arrival),
            None => Task::none(),
        }
    }

    pub(super) fn load_new_tab(&mut self, tab: Tab, at: usize, arrival: Arrival) -> TabId {
        let id = tab.id;
        let history = tab.history.clone();
        self.tabs.insert(at, tab);
        let task = self.load(id, history, arrival);
        self.defer(task);
        id
    }

    pub(super) fn defer(&mut self, task: Task<Message>) {
        self.deferred.push(task);
    }

    pub(super) fn take_deferred(&mut self) -> Task<Message> {
        Task::batch(std::mem::take(&mut self.deferred))
    }
}

impl Tab {
    pub(super) fn heading_to(&self) -> &History {
        self.loading
            .as_ref()
            .map_or(&self.history, |loading| &loading.history)
    }

    pub(super) fn is_slow(&self) -> bool {
        self.loading.as_ref().is_some_and(|loading| loading.slow)
    }

    fn outdates_loading(&self) -> bool {
        let touched = self.content.loaded().map(|loaded| loaded.touched);
        self.loading.as_ref().is_some_and(|loading| {
            touched.is_some()
                && loading.touched != touched
                && same_path(&loading.history.current().path, self.path())
        })
    }

    pub(super) fn place_at(&mut self, offset: usize) {
        let block = self.content.loaded().and_then(|loaded| {
            let block = loaded.document.block_at(offset)?;
            loaded.document.index_of(block.id())
        });
        if let Some(block) = block {
            self.history.current_mut().position = Some(ScrollPosition { block, within: 0.0 });
        }
    }
}

fn fetch(
    entry: &HistoryEntry,
    theme: &iced::Theme,
    dark: bool,
    drafts: Option<&DraftStore>,
) -> Fetched {
    let mut content = Content::load(entry, theme);
    let draft = drafts.map_or(Found::Nothing, |store| {
        recover(&mut content, store, &entry.path)
    });
    Fetched {
        content,
        dark,
        draft,
    }
}

fn recover(content: &mut Content, store: &DraftStore, path: &Path) -> Found {
    if let Content::Missing { draft } = content {
        *draft = matches!(store.load(path), Ok(Some(_)));
        return Found::Nothing;
    }
    let Some(loaded) = content.loaded_mut() else {
        return Found::Nothing;
    };
    let draft = match store.load(path) {
        Ok(Some(draft)) => draft,
        Ok(None) => return Found::Nothing,
        Err(error) => return Found::Unreadable(error.into()),
    };
    match draft.recovery(loaded.document.source()) {
        Recovery::Restore => {
            loaded.replace_text(draft.text);
            Found::Restored
        }
        Recovery::Conflict => {
            loaded.prompt = Some(Prompt::DraftConflict { draft: draft.text });
            Found::Nothing
        }
        Recovery::Obsolete => Found::Obsolete,
    }
}

fn watch_arrival(id: TabId, ticket: u64, receiver: Receiver<Fetched>) -> Task<Message> {
    let (sender, messages) = unbounded();
    let failed = sender.clone();
    let send =
        move |fetched: Option<Fetched>| LoadMessage::Arrived(id, ticket, Parcel::new(fetched));
    let spawned = thread::Builder::new()
        .name("voile-arrival".to_owned())
        .spawn(move || {
            let fetched = match receiver.recv_timeout(SLOW_AFTER) {
                Err(RecvTimeoutError::Timeout) => {
                    let _ = sender.unbounded_send(LoadMessage::Slow(id, ticket));
                    receiver.recv().ok()
                }
                fetched => fetched.ok(),
            };
            let _ = sender.unbounded_send(send(fetched));
        });
    if spawned.is_err() {
        let _ = failed.unbounded_send(send_failure(id, ticket));
    }
    drop(failed);
    Task::stream(messages).map(Message::Loading)
}

fn send_failure(id: TabId, ticket: u64) -> LoadMessage {
    LoadMessage::Arrived(id, ticket, Parcel::new(None))
}

pub(super) fn waiting_view<'a>(slow: bool) -> Element<'a, Message> {
    if slow {
        let label = text(Reading::Loading).size(15).style(faded_text);
        container(label).center(Fill).into()
    } else {
        space().width(Fill).height(Fill).into()
    }
}
