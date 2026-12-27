use std::path::PathBuf;

use iced::Task;
use voile_core::disk::PathKind;
use voile_core::link::{HistoryEntry, LinkTarget, ScrollPosition};

use super::drafting::After;
use super::loading::{Arrival, Probe};
use super::search;
use super::tab::{Restore, TabId};
use super::{Browser, Go, Message};
use crate::i18n::Phrase;
use crate::i18n::window::Notice;
use crate::render::PageLayout;

impl Browser {
    pub(super) fn follow_link(&mut self, raw: &str) -> Task<Message> {
        let new_tab = self.middle_click || self.modifiers.command();
        let Some(tab) = self.active_tab() else {
            return Task::none();
        };
        let root = self
            .libraries
            .registry()
            .and_then(|registry| registry.library_of(tab.path()))
            .map(|entry| entry.root().to_path_buf());
        let target = LinkTarget::resolve_in(raw, &tab.base_dir(), root.as_deref());
        self.go_to(target, new_tab, true)
    }

    pub(super) fn submit_address(&mut self) -> Task<Message> {
        let input = self.address.trim().trim_matches('"').trim().to_owned();
        if input.is_empty() {
            return Task::none();
        }
        let target = LinkTarget::resolve(&input, &self.address_base());
        match &target {
            LinkTarget::File { path, .. } => {
                let path = path.clone();
                self.probe(&path, Probe::Address { input, target })
            }
            _ => self.submit_target(&input, target, PathKind::Missing),
        }
    }

    pub(super) fn submit_target(
        &mut self,
        input: &str,
        target: LinkTarget,
        kind: PathKind,
    ) -> Task<Message> {
        if let Some(text) = search::search_text(input, &target, kind) {
            return self.start_search(text);
        }
        if kind == PathKind::Folder {
            return self.enter_folder(input);
        }
        let new_tab = self.active_document().is_none() && !self.active_is_blank();
        self.go_to(target, new_tab, false)
    }

    pub(super) fn address_base(&self) -> PathBuf {
        match self.active_document() {
            Some(tab) => tab.base_dir(),
            None => std::env::current_dir().unwrap_or_default(),
        }
    }

    fn go_to(&mut self, target: LinkTarget, new_tab: bool, linked: bool) -> Task<Message> {
        let entry = match target {
            LinkTarget::External(url) => return self.open_external(url),
            LinkTarget::Unsupported(url) => {
                self.status = Some(Notice::UnsupportedLink { url }.into());
                return Task::none();
            }
            LinkTarget::SameDocument { anchor } => match self.active_document() {
                Some(tab) => HistoryEntry {
                    anchor,
                    position: None,
                    ..tab.history.current().clone()
                },
                None => return Task::none(),
            },
            LinkTarget::File { path, anchor } if linked => HistoryEntry::linked(path, anchor),
            LinkTarget::File { path, anchor } => HistoryEntry::new(path, anchor),
        };
        if !new_tab {
            return self.leave_then(Go::Push(entry));
        }
        if self.active_document().is_none() {
            return self.open_tab(entry, true);
        }
        self.status = Some(
            Notice::OpenedInNewTab {
                path: entry.path.display().to_string(),
            }
            .into(),
        );
        self.open_tab(entry, false)
    }

    pub(super) fn step(&mut self, go: Go) -> Task<Message> {
        let Some(tab) = self.active_tab() else {
            return Task::none();
        };
        let possible = match go {
            Go::Back => tab.heading_to().can_go_back(),
            Go::Forward => tab.heading_to().can_go_forward(),
            Go::Reload => tab.is_document(),
            Go::Push(_) | Go::PushAt(..) | Go::Activate(_) => true,
        };
        if possible {
            self.leave_then(go)
        } else {
            Task::none()
        }
    }

    pub(super) fn leave_then(&self, go: Go) -> Task<Message> {
        let go = Message::Go(go);
        let next = Task::done(match self.active.filter(|_| self.split.is_some()) {
            Some(id) => Message::On(id, Box::new(go)),
            None => go,
        });
        if let Some(tab) = self.active_tab()
            && let Some(loaded) = tab.content.loaded()
        {
            let id = tab.id;
            return loaded
                .page
                .measure()
                .collect()
                .map(move |layouts| Message::Remember(id, layouts.into_iter().next()))
                .chain(next);
        }
        next
    }

    pub(super) fn remember(&mut self, id: TabId, layout: Option<&PageLayout>) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        if let Some((block, within)) = layout.and_then(PageLayout::top_block) {
            tab.history.current_mut().position = Some(ScrollPosition { block, within });
        }
    }

    pub(super) fn go(&mut self, go: Go) -> Task<Message> {
        self.status = None;
        if let Go::Activate(id) = go {
            if self.split.is_some_and(|split| split.other == id) {
                return self.switch_half();
            }
            if self.tab_index(id).is_some() {
                if self.active != Some(id) {
                    self.previous = self.active;
                }
                self.active = Some(id);
                return self.show_active(true);
            }
            return Task::none();
        }
        match self.active {
            Some(id) => self.settle(vec![id], After::Go(id, go)),
            None => Task::none(),
        }
    }

    pub(super) fn go_in(&mut self, id: TabId, go: Go) -> Task<Message> {
        let Some(tab) = self.tab_mut(id) else {
            return Task::none();
        };
        let mut next = tab.heading_to().clone();
        let mut arrival = Arrival::Plain;
        let moved = match go {
            Go::Push(entry) => {
                next.push(entry);
                true
            }
            Go::PushAt(entry, offset) => {
                next.push(entry);
                arrival = Arrival::Offset(offset);
                true
            }
            Go::Back => next.back().is_some(),
            Go::Forward => next.forward().is_some(),
            Go::Reload | Go::Activate(_) => false,
        };
        let same_page =
            moved && next.current().path == tab.path() && tab.content.loaded().is_some();
        if !same_page {
            return self.load(id, next, arrival);
        }
        tab.history = next;
        tab.loading = None;
        if let Arrival::Offset(offset) = arrival {
            tab.place_at(offset);
        }
        tab.arrive_at_place();
        self.refresh_shown(id)
    }

    pub(super) fn show_active(&mut self, fresh_view: bool) -> Task<Message> {
        let serial = self.new_serial();
        if self.shows_blank() {
            self.refresh_waiting_drafts();
        }
        self.sync_source();
        let Some(tab) = self.active_tab_mut() else {
            self.address.clear();
            return Task::none();
        };
        if fresh_view {
            tab.serial = serial;
        }
        let address = tab.address();
        let restore = tab.restore();
        self.address = address;
        match restore {
            Restore::Nothing => Task::none(),
            Restore::Scrolled(task) => task,
            Restore::MissingAnchor(anchor) => {
                self.status = Some(Notice::NoHeading { anchor }.into());
                Task::none()
            }
        }
    }

    pub(super) fn open_external(&mut self, url: String) -> Task<Message> {
        self.status = Some(Notice::OpeningExternal { url: url.clone() }.into());
        let opened = url.clone();
        Task::perform(
            async move { open::that_detached(&opened).map_err(Phrase::from) },
            move |result| Message::ExternalOpened(url.clone(), result),
        )
    }
}
