mod confirm;
mod preview;
mod replacing;
mod run;
mod selection;
mod view;

use std::path::PathBuf;
use std::sync::Arc;

use iced::Task;
use iced::widget::Id;
use voile_core::batch::{BatchReport, TagChange};
use voile_core::tags::split_tags;

use super::organize::{OrganizeMessage, Start};
use super::search::{SearchMessage, SearchPage};
use super::{Browser, Message};
use crate::i18n::Phrase;
pub(crate) use confirm::Pending;
pub(crate) use preview::ReplaceState;
pub(crate) use selection::BatchSelection;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    AddTags,
    RemoveTags,
    Archive,
    Unarchive,
    Replace,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum BatchMessage {
    Check(usize, bool),
    SelectAll,
    Clear,
    Open(Action),
    Input(String),
    ToggleTag(String),
    Find(String),
    With(String),
    Submit,
    Previewed(u64, Arc<Result<preview::Previewed, Phrase>>),
    Apply,
    Include(usize, bool),
    Confirm,
    Back,
    Close,
    Done(Action, Arc<Result<BatchReport, Phrase>>),
    Dismiss,
    Merge,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) enum Panel {
    #[default]
    Closed,
    Tags {
        action: Action,
        input: String,
    },
    Replace(ReplaceState),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Outcome {
    pub(crate) action: Action,
    pub(crate) report: BatchReport,
}

#[derive(Debug, Default)]
pub(crate) struct Batch {
    pub(crate) selection: BatchSelection,
    pub(crate) panel: Panel,
    pub(crate) pending: Option<Pending>,
    pub(crate) outcome: Option<Outcome>,
    pub(crate) running: bool,
    serial: u64,
}

pub(in crate::browser) fn tags_input_id() -> Id {
    Id::new("batch-tags-input")
}

pub(in crate::browser) fn find_input_id() -> Id {
    Id::new("batch-find-input")
}

pub(in crate::browser) fn with_input_id() -> Id {
    Id::new("batch-with-input")
}

pub(in crate::browser) fn is_input(id: &Id) -> bool {
    *id == tags_input_id() || *id == find_input_id() || *id == with_input_id()
}

fn batch(message: BatchMessage) -> Message {
    Message::Search(SearchMessage::Batch(message))
}

impl Browser {
    pub(in crate::browser) fn batch(&mut self, message: BatchMessage) -> Task<Message> {
        match message {
            BatchMessage::Previewed(serial, preview) => {
                self.previewed(serial, &preview);
                Task::none()
            }
            BatchMessage::Submit => self.submit_batch(),
            BatchMessage::Open(action @ (Action::Archive | Action::Unarchive)) => {
                self.ask_archive(action);
                Task::none()
            }
            BatchMessage::Apply => {
                self.ask_replace();
                Task::none()
            }
            BatchMessage::Confirm => self.run_batch(),
            BatchMessage::Done(action, report) => {
                self.batch_done(action, &report);
                Task::none()
            }
            BatchMessage::Merge => self.merge_selected(),
            message => {
                let page = self.search_page_mut();
                let shown = page_results(page);
                page.batch.update(&shown, message);
                Task::none()
            }
        }
    }

    fn merge_selected(&mut self) -> Task<Message> {
        let page = self.search_page();
        let shown = page_results(page);
        let paths = page.batch.selection.ordered(&shown);
        self.organize(OrganizeMessage::Start(Start::MergeFrom(paths)))
    }

    fn ask_archive(&mut self, action: Action) {
        let page = self.search_page_mut();
        page.batch.panel = Panel::Closed;
        let change = if action == Action::Archive {
            TagChange::Archive
        } else {
            TagChange::Unarchive
        };
        let pending = Pending::tags(action, change, page.batch.selection.paths());
        self.ask_batch(pending);
    }

    fn submit_batch(&mut self) -> Task<Message> {
        let state = &self.search_page().batch;
        match &state.panel {
            Panel::Tags { action, input } => {
                let tags = split_tags(input);
                if tags.is_empty() {
                    return Task::none();
                }
                let change = if *action == Action::AddTags {
                    TagChange::Add(tags)
                } else {
                    TagChange::Remove(tags)
                };
                let pending = Pending::tags(*action, change, state.selection.paths());
                self.ask_batch(pending);
                Task::none()
            }
            Panel::Replace(_) => self.preview_replace(),
            Panel::Closed => Task::none(),
        }
    }
}

fn page_results(page: &SearchPage) -> Vec<voile_core::library::IndexedDocument> {
    page.results.as_ref().map_or_else(Vec::new, |results| {
        results
            .hits
            .iter()
            .map(|hit| hit.document.clone())
            .collect()
    })
}

impl Batch {
    fn update(&mut self, shown: &[voile_core::library::IndexedDocument], message: BatchMessage) {
        match message {
            BatchMessage::Check(index, selected) => {
                if let Some(document) = shown.get(index) {
                    self.reselect(|selection| selection.set(document, selected));
                }
            }
            BatchMessage::SelectAll => self.reselect(|selection| selection.select_all(shown)),
            BatchMessage::Clear => self.reselect(BatchSelection::clear),
            BatchMessage::Open(action) => {
                self.pending = None;
                self.panel = match action {
                    Action::AddTags | Action::RemoveTags => Panel::Tags {
                        action,
                        input: String::new(),
                    },
                    Action::Replace => Panel::Replace(ReplaceState::default()),
                    Action::Archive | Action::Unarchive => Panel::Closed,
                };
            }
            BatchMessage::Input(text) => {
                if let Panel::Tags { input, .. } = &mut self.panel {
                    *input = text;
                }
            }
            BatchMessage::ToggleTag(tag) => {
                if let Panel::Tags { input, .. } = &mut self.panel {
                    *input = toggle_tag(input, &tag);
                }
            }
            BatchMessage::Find(text) => self.replace_state(|state| state.set_find(text)),
            BatchMessage::With(text) => self.replace_state(|state| state.set_with(text)),
            BatchMessage::Include(index, include) => {
                self.replace_state(|state| state.include(index, include));
            }
            BatchMessage::Back => self.pending = None,
            BatchMessage::Close => {
                self.pending = None;
                self.panel = Panel::Closed;
            }
            BatchMessage::Dismiss => self.outcome = None,
            BatchMessage::Previewed(..)
            | BatchMessage::Submit
            | BatchMessage::Apply
            | BatchMessage::Confirm
            | BatchMessage::Done(..)
            | BatchMessage::Merge => {}
        }
    }

    pub(in crate::browser) fn forget(&mut self, paths: &[PathBuf]) {
        self.reselect(|selection| selection.remove(paths));
    }

    fn reselect(&mut self, change: impl FnOnce(&mut BatchSelection)) {
        let before = self.selection.paths();
        change(&mut self.selection);
        if self.selection.paths() == before {
            return;
        }
        self.pending = None;
        if self.selection.is_empty() {
            self.panel = Panel::Closed;
        }
        self.replace_state(ReplaceState::forget);
    }

    fn replace_state(&mut self, change: impl FnOnce(&mut ReplaceState)) {
        if let Panel::Replace(state) = &mut self.panel {
            change(state);
        }
    }

    fn next_serial(&mut self) -> u64 {
        self.serial += 1;
        self.serial
    }

    fn is_current(&self, serial: u64) -> bool {
        self.serial == serial
    }
}

fn toggle_tag(input: &str, tag: &str) -> String {
    let mut tags = split_tags(input);
    let key = voile_core::library::tag_key(tag);
    let before = tags.len();
    tags.retain(|known| voile_core::library::tag_key(known) != key);
    if tags.len() == before {
        tags.push(tag.to_owned());
    }
    tags.iter()
        .map(|tag| quote(tag))
        .collect::<Vec<_>>()
        .join(" ")
}

fn quote(tag: &str) -> String {
    let plain = !tag.contains(|ch: char| {
        ch.is_whitespace() || matches!(ch, ',' | '，' | '、' | '"' | '「' | '」')
    });
    if plain {
        tag.to_owned()
    } else if tag.contains('"') {
        format!("「{tag}」")
    } else {
        format!("\"{tag}\"")
    }
}
