mod address;
mod open;
mod tab;
mod view;

use std::path::PathBuf;
use std::sync::Arc;
use std::thread;

use iced::Task;
use iced::futures::channel::oneshot;
use voile_core::library::{LibraryEntry, Scope, tag_key};
use voile_core::search::{SearchQuery, SearchResults, search, terms};
use voile_core::watch::same_path;

use super::batch::{Batch, BatchMessage};
use super::{Browser, Message};
pub(crate) use address::search_text;

const LIMIT: usize = 200;
const NO_LIBRARY: &str = "沒有書庫可以搜尋（按工具列「書庫」新增）";

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SearchMessage {
    Input(String),
    Submit,
    Scope(Option<PathBuf>),
    Finished(u64, Arc<SearchResults>),
    Pick { index: usize, background: bool },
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

    pub(crate) fn title(&self) -> String {
        let text = self.text.trim();
        match (text.is_empty(), self.tags.is_empty()) {
            (false, _) => format!("搜尋：{text}"),
            (true, false) => format!("標籤：{}", self.tags.join("、")),
            (true, true) => "搜尋".to_owned(),
        }
    }

    pub(crate) fn hint(&self) -> String {
        let hint = format!("搜尋書庫：{}", self.text.trim());
        if self.tags.is_empty() {
            hint
        } else {
            format!("{hint}　標籤：{}", self.tags.join("、"))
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
                if let Some(page) = self.search_page_mut() {
                    page.input = text;
                }
                Task::none()
            }
            SearchMessage::Submit => {
                let Some(page) = self.search_page_mut() else {
                    return Task::none();
                };
                page.text = page.input.trim().to_owned();
                let text = page.text.clone();
                self.address = text;
                self.run_search()
            }
            SearchMessage::Scope(library) => {
                if let Some(page) = self.search_page_mut() {
                    page.library = library;
                }
                self.run_search()
            }
            SearchMessage::Finished(serial, results) => {
                if let Some(page) = self.search_page_mut()
                    && page.pending == Some(serial)
                {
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
                if let Some(page) = self.search_page_mut()
                    && !page
                        .tags
                        .iter()
                        .any(|known| tag_key(known) == tag_key(&tag))
                {
                    page.tags.push(tag);
                }
                self.run_search()
            }
            SearchMessage::RemoveTag(tag) => {
                if let Some(page) = self.search_page_mut() {
                    page.tags.retain(|known| *known != tag);
                }
                self.run_search()
            }
            SearchMessage::IncludeArchived(include) => {
                if let Some(page) = self.search_page_mut() {
                    page.include_archived = include;
                }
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
            self.status = Some(NO_LIBRARY.to_owned());
            return Task::none();
        }
        let shown = self.open_search_tab(text, tags);
        let searched = self.run_search();
        Task::batch([shown, searched])
    }

    pub(super) fn refresh_search(&mut self) -> Task<Message> {
        if self.search_page().is_some() {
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
        let Some(page) = self.search_page_mut() else {
            return Task::none();
        };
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

    pub(super) fn search_page(&self) -> Option<&SearchPage> {
        self.tabs.iter().find_map(|tab| tab.search_page())
    }

    pub(in crate::browser) fn search_page_mut(&mut self) -> Option<&mut SearchPage> {
        self.tabs.iter_mut().find_map(|tab| tab.search_page_mut())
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
