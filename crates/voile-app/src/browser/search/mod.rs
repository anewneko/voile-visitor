mod address;
mod dialog;
mod open;
mod view;

use std::path::PathBuf;
use std::sync::Arc;
use std::thread;

use iced::Task;
use iced::futures::channel::oneshot;
use voile_core::library::{LibraryEntry, LibraryId, Scope, tag_key};
use voile_core::search::{SearchQuery, SearchResults, search, terms};
use voile_core::watch::same_path;

use super::batch::{Batch, BatchMessage};
use super::dialog::Dialog;
use super::{Browser, Message};
use crate::i18n::List;
use crate::i18n::search::{Search, Title};
pub(crate) use address::search_text;

const LIMIT: usize = 200;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SearchMessage {
    Input(String),
    Submit,
    Scope(Option<PathBuf>),
    Finished(u64, Arc<SearchResults>),
    Pick { index: usize, background: bool },
    Show,
    ShowIn(LibraryId),
    Scrolled(f32),
    LibraryInput(String),
    LibrarySubmit,
    AddTag(String),
    RemoveTag(String),
    IncludeArchived(bool),
    Batch(BatchMessage),
}

#[derive(Debug, Default)]
pub(crate) struct Searches {
    serial: u64,
    library_input: String,
    pub(crate) page: SearchPage,
}

impl Searches {
    pub(crate) fn library_input(&self) -> &str {
        &self.library_input
    }
}

#[derive(Debug, Default)]
pub(crate) struct SearchPage {
    pub(crate) input: String,
    pub(crate) text: String,
    pub(crate) library: Option<PathBuf>,
    pub(crate) tags: Vec<String>,
    pub(crate) include_archived: bool,
    pub(crate) results: Option<Arc<SearchResults>>,
    pub(crate) pending: Option<u64>,
    pub(crate) batch: Batch,
    pub(crate) scroll: f32,
}

impl SearchPage {
    pub(crate) fn new(text: String, library: Option<PathBuf>) -> Self {
        Self {
            input: text.clone(),
            text,
            library,
            ..Self::default()
        }
    }

    pub(crate) fn title(&self) -> Title {
        let text = self.text.trim();
        match (text.is_empty(), self.tags.is_empty()) {
            (false, _) => Title::Text {
                text: text.to_owned(),
            },
            (true, false) => Title::Tags {
                tags: List(self.tags.clone()),
            },
            (true, true) => Title::Empty,
        }
    }

    pub(crate) fn terms(&self) -> Vec<String> {
        terms(&self.text)
    }

    fn query(&self, entries: &[LibraryEntry]) -> SearchQuery {
        let chosen = self
            .library
            .as_deref()
            .and_then(|root| entries.iter().find(|entry| same_path(entry.root(), root)));
        SearchQuery {
            text: self.text.clone(),
            scope: chosen.map_or(Scope::All, |entry| Scope::One(entry.id().clone())),
            tags: self.tags.clone(),
            include_archived: self.include_archived,
        }
    }

    pub(crate) fn is_searching(&self) -> bool {
        self.pending.is_some()
    }
}

impl Browser {
    pub(super) fn search(&mut self, message: SearchMessage) -> Task<Message> {
        match message {
            SearchMessage::Input(text) => {
                self.search_page_mut().input = text;
                Task::none()
            }
            SearchMessage::Submit => {
                let page = self.search_page_mut();
                page.text = page.input.trim().to_owned();
                self.run_search()
            }
            SearchMessage::Scope(library) => {
                self.search_page_mut().library = library;
                self.run_search()
            }
            SearchMessage::Finished(serial, results) => {
                let page = self.search_page_mut();
                if page.pending == Some(serial) {
                    page.pending = None;
                    page.batch
                        .selection
                        .update(results.hits.iter().map(|hit| &hit.document));
                    page.results = Some(results);
                }
                Task::none()
            }
            SearchMessage::Pick { index, background } => {
                let background = background || self.modifiers.command();
                self.open_hit(index, background)
            }
            SearchMessage::Show => self.show_search_dialog(),
            SearchMessage::ShowIn(id) => self.show_search_in(&id),
            SearchMessage::Scrolled(offset) => {
                self.search_page_mut().scroll = offset;
                Task::none()
            }
            SearchMessage::LibraryInput(text) => {
                self.searches.library_input = text;
                Task::none()
            }
            SearchMessage::LibrarySubmit => {
                let text = std::mem::take(&mut self.searches.library_input);
                let text = text.trim().to_owned();
                if text.is_empty() {
                    Task::none()
                } else {
                    self.start_search(text)
                }
            }
            SearchMessage::AddTag(tag) => {
                self.tagging.reset_options();
                let page = self.search_page_mut();
                if !page
                    .tags
                    .iter()
                    .any(|known| tag_key(known) == tag_key(&tag))
                {
                    page.tags.push(tag);
                }
                self.run_search()
            }
            SearchMessage::RemoveTag(tag) => {
                self.search_page_mut().tags.retain(|known| *known != tag);
                self.run_search()
            }
            SearchMessage::IncludeArchived(include) => {
                self.search_page_mut().include_archived = include;
                self.run_search()
            }
            SearchMessage::Batch(message) => self.batch(message),
        }
    }

    pub(super) fn start_search(&mut self, text: String) -> Task<Message> {
        self.start_search_with(text, Vec::new())
    }

    pub(in crate::browser) fn search_by_tag(&mut self, tag: String) -> Task<Message> {
        self.start_search_with(String::new(), vec![tag])
    }

    fn start_search_with(&mut self, text: String, tags: Vec<String>) -> Task<Message> {
        if self.libraries.entries().is_empty() {
            self.status = Some(Search::NoLibrary.into());
            return Task::none();
        }
        let shown = self.open_search_dialog(text, tags);
        let searched = self.run_search();
        Task::batch([shown, searched])
    }

    pub(super) fn refresh_search(&mut self) -> Task<Message> {
        if self.is_showing(&Dialog::Search) {
            self.run_search()
        } else {
            Task::none()
        }
    }

    fn run_search(&mut self) -> Task<Message> {
        self.searches.serial += 1;
        let serial = self.searches.serial;
        let registry = self.libraries.registry().cloned();
        let entries = self.libraries.entries().to_vec();
        let page = self.search_page_mut();
        let query = page.query(&entries);
        let Some(registry) = registry.filter(|_| !query.is_empty()) else {
            page.pending = None;
            page.results = None;
            return Task::none();
        };
        page.pending = Some(serial);
        Task::perform(
            in_background(move || search(&registry, &query, LIMIT)),
            move |results| {
                Message::Search(SearchMessage::Finished(
                    serial,
                    Arc::new(results.unwrap_or_default()),
                ))
            },
        )
    }

    pub(in crate::browser) fn search_page(&self) -> &SearchPage {
        &self.searches.page
    }

    pub(in crate::browser) fn search_page_mut(&mut self) -> &mut SearchPage {
        &mut self.searches.page
    }
}

pub(in crate::browser) async fn in_background<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let (sender, receiver) = oneshot::channel();
    let spawned = thread::Builder::new()
        .name("voile-search".to_owned())
        .spawn(move || {
            let _ = sender.send(work());
        });
    if spawned.is_err() {
        return None;
    }
    receiver.await.ok()
}
