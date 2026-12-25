mod dropdown;
mod query;
mod source;
mod view;

#[cfg(test)]
mod tests;

use std::path::Path;
use std::time::Duration;

use iced::Task;
use iced::widget::scrollable::AbsoluteOffset;
use iced::widget::{Id, operation};
use voile_core::link::LinkTarget;
use voile_core::watch::same_path;

use super::search::in_background;
use super::tab::{Tab, TabId};
use super::{Browser, Message};
use crate::i18n::Phrase;
use crate::i18n::common::Common;
use crate::i18n::completion::Fault;
use query::{Place, Query};
use source::{Candidate, Listed, Section};

const TIMEOUT: Duration = Duration::from_secs(5);
const ROW_HEIGHT: f32 = 28.0;
const LIST_HEIGHT: f32 = ROW_HEIGHT * 10.0;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum CompletionMessage {
    Key { forward: bool },
    Step { forward: bool },
    Listed(u64, Listed),
    Pick(usize),
    Scrolled(f32),
    Close,
}

#[derive(Debug, Default)]
pub(crate) struct Completion {
    serial: u64,
    round: Option<Round>,
}

#[derive(Debug)]
struct Round {
    serial: u64,
    tab: Option<TabId>,
    query: Query,
    shown: String,
    listing: Listing,
    position: Option<isize>,
    offset: f32,
}

#[derive(Debug, PartialEq)]
enum Listing {
    Loading,
    Ready(Vec<Candidate>),
    Failed(Phrase),
}

impl Completion {
    pub(crate) fn is_open(&self) -> bool {
        self.round.is_some()
    }

    pub(crate) fn close(&mut self) {
        self.round = None;
    }

    #[cfg(test)]
    pub(crate) fn offset(&self) -> f32 {
        self.round.as_ref().map_or(0.0, |round| round.offset)
    }
}

impl Round {
    fn candidates(&self) -> &[Candidate] {
        match &self.listing {
            Listing::Ready(candidates) => candidates,
            Listing::Loading | Listing::Failed(_) => &[],
        }
    }

    fn current(&self) -> Option<usize> {
        let count = isize::try_from(self.candidates().len()).ok()?;
        usize::try_from(self.position?.checked_rem_euclid(count)?).ok()
    }

    fn continues(&self, forward: bool) -> bool {
        match &self.listing {
            Listing::Loading => true,
            Listing::Failed(_) => false,
            Listing::Ready(candidates) => match candidates.as_slice() {
                [] => false,
                [only] => self.position.is_none() || !(only.folder && forward),
                _ => true,
            },
        }
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "清單筆數遠小於 f32 能精確表示的範圍"
    )]
    fn reveal(&mut self, index: usize) {
        let top = index as f32 * ROW_HEIGHT;
        let lowest = top + ROW_HEIGHT - LIST_HEIGHT;
        self.offset = self.offset.clamp(lowest.max(0.0), top);
    }
}

fn list_id() -> Id {
    Id::new("completion-list")
}

impl Browser {
    pub(super) fn completing(&mut self, message: CompletionMessage) -> Task<Message> {
        match message {
            CompletionMessage::Key { forward } => {
                operation::is_focused(Self::address_id()).then(move |focused| {
                    if focused {
                        Task::done(Message::Completion(CompletionMessage::Step { forward }))
                    } else {
                        Task::none()
                    }
                })
            }
            CompletionMessage::Step { forward } => self.step_completion(forward),
            CompletionMessage::Listed(serial, listed) => self.list_candidates(serial, listed),
            CompletionMessage::Pick(index) => {
                let filled = self.fill(index);
                self.completion.close();
                operation::focus(Self::address_id()).chain(filled)
            }
            CompletionMessage::Scrolled(offset) => {
                if let Some(round) = &mut self.completion.round {
                    round.offset = offset;
                }
                Task::none()
            }
            CompletionMessage::Close => {
                self.completion.close();
                Task::none()
            }
        }
    }

    pub(super) fn sync_completion(&mut self) {
        let covered = self.dialog.is_some()
            || self.menu
            || self.organizer.context_open()
            || self.tab_menu.is_open()
            || self.sidebar.menu.is_open()
            || self.tagging.is_open();
        let stale =
            |round: &mut Round| covered || round.shown != self.address || round.tab != self.active;
        if self.completion.round.as_mut().is_some_and(stale) {
            self.completion.close();
        }
    }

    fn step_completion(&mut self, forward: bool) -> Task<Message> {
        let Some(round) = self
            .completion
            .round
            .as_mut()
            .filter(|round| round.continues(forward))
        else {
            return self.start_completion(forward);
        };
        round.position = Some(match round.position {
            Some(position) if forward => position + 1,
            Some(position) => position - 1,
            None => first_position(forward),
        });
        match round.current() {
            Some(index) => self.fill(index),
            None => Task::none(),
        }
    }

    fn start_completion(&mut self, forward: bool) -> Task<Message> {
        let query = Query::parse(&self.address);
        self.start_round(query, Some(first_position(forward)))
    }

    pub(super) fn enter_folder(&mut self, address: &str) -> Task<Message> {
        let query = Query::inside(address);
        self.address.clone_from(&query.head);
        let listing = self.start_round(query, None);
        operation::move_cursor_to_end(Self::address_id()).chain(listing)
    }

    fn start_round(&mut self, query: Query, position: Option<isize>) -> Task<Message> {
        self.close_menus();
        self.completion.serial += 1;
        let serial = self.completion.serial;
        self.completion.round = Some(Round {
            serial,
            tab: self.active,
            query: query.clone(),
            shown: self.address.clone(),
            listing: Listing::Loading,
            position,
            offset: 0.0,
        });
        let base = self.address_base();
        let Query { head, stem, place } = query;
        match place {
            Place::Folder { separator } => read(serial, move || {
                source::list_folder(&head, &stem, separator, &base)
            }),
            Place::Sections { document } if document.is_empty() => {
                let sections = self
                    .active_document()
                    .and_then(open_sections)
                    .ok_or_else(|| Fault::NoDocument.into());
                let listed = sections.map(|sections| source::match_sections(sections, &stem));
                self.list_candidates(serial, listed)
            }
            Place::Sections { document } => {
                if let Some(sections) = self.sections_in_tabs(&document, &base) {
                    let candidates = source::match_sections(sections, &stem);
                    return self.list_candidates(serial, Ok(candidates));
                }
                let registry = self.libraries.registry().cloned();
                read(serial, move || {
                    source::read_sections(&document, &base, registry.as_ref())
                        .map(|sections| source::match_sections(sections, &stem))
                })
            }
        }
    }

    fn sections_in_tabs(&self, document: &str, base: &Path) -> Option<Vec<Section>> {
        let opened = |path: &Path| {
            self.tabs
                .iter()
                .find(|tab| tab.content.loaded().is_some() && same_path(tab.path(), path))
        };
        let target = LinkTarget::resolve_with(document, base, |path| opened(path).is_some());
        let LinkTarget::File { path, .. } = target else {
            return None;
        };
        opened(&path).and_then(open_sections)
    }

    fn list_candidates(&mut self, serial: u64, listed: Listed) -> Task<Message> {
        let Some(round) = self
            .completion
            .round
            .as_mut()
            .filter(|round| round.serial == serial)
        else {
            return Task::none();
        };
        round.listing = match listed {
            Ok(candidates) => Listing::Ready(candidates),
            Err(reason) => Listing::Failed(reason),
        };
        match round.current() {
            Some(index) => self.fill(index),
            None => operation::scroll_to(list_id(), AbsoluteOffset { x: 0.0, y: 0.0 }),
        }
    }

    fn fill(&mut self, index: usize) -> Task<Message> {
        let Some(round) = &mut self.completion.round else {
            return Task::none();
        };
        let Some(candidate) = round.candidates().get(index) else {
            return Task::none();
        };
        let address = format!("{}{}", round.query.head, candidate.insert);
        round.shown.clone_from(&address);
        round.reveal(index);
        let y = round.offset;
        self.address = address;
        operation::move_cursor_to_end(Self::address_id()).chain(operation::scroll_to(
            list_id(),
            AbsoluteOffset { x: 0.0, y },
        ))
    }
}

fn first_position(forward: bool) -> isize {
    if forward { 0 } else { -1 }
}

fn open_sections(tab: &Tab) -> Option<Vec<Section>> {
    let loaded = tab.content.loaded()?;
    Some(source::sections_of(&loaded.document))
}

fn read(serial: u64, work: impl FnOnce() -> Listed + Send + 'static) -> Task<Message> {
    Task::perform(
        in_background(move || source::within(TIMEOUT, work)),
        move |listed| {
            let listed = listed.unwrap_or_else(|| Err(Common::NoBackground.into()));
            Message::Completion(CompletionMessage::Listed(serial, listed))
        },
    )
}
