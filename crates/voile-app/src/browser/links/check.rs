use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

use iced::Task;
use voile_core::document::Document;
use voile_core::graph::{backlinks, check};
use voile_core::watch::same_path;

use super::{Checked, LinkMessage, links};
use crate::browser::search::in_background;
use crate::browser::tab::{Tab, TabId};
use crate::browser::{Browser, Message};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Subject {
    tab: TabId,
    serial: u64,
    path: PathBuf,
    revision: u64,
    source: String,
}

impl Subject {
    fn is(&self, tab: &Tab, revision: u64, source: &str) -> bool {
        self.tab == tab.id
            && self.serial == tab.serial
            && self.revision == revision
            && self.path == tab.path()
            && self.source == source
    }
}

impl Browser {
    pub(super) fn check_active(&mut self) -> Task<Message> {
        let Some(registry) = self.libraries.registry() else {
            return Task::none();
        };
        let Some(tab) = self.active_document() else {
            return Task::none();
        };
        let Some(loaded) = tab
            .content
            .loaded()
            .filter(|loaded| !loaded.editor.is_editing())
        else {
            return Task::none();
        };
        let id = tab.id;
        if registry.library_of(tab.path()).is_none() {
            self.forget(id);
            return Task::none();
        }
        let revision = self.links.revision;
        let source = loaded.document.source();
        if let Some(subject) = &self.links.subject
            && subject.is(tab, revision, source)
        {
            return Task::none();
        }
        let subject = Subject {
            tab: id,
            serial: tab.serial,
            path: tab.path().to_path_buf(),
            revision,
            source: source.to_owned(),
        };
        let registry = registry.clone();
        let path = subject.path.clone();
        let source = subject.source.clone();
        self.links.subject = Some(subject);
        let open: Vec<TabId> = self.tabs.iter().map(|tab| tab.id).collect();
        self.links.shown.retain(|id, _| open.contains(id));
        let serial = self.links.next_serial();
        Task::perform(
            in_background(move || {
                let document = Document::new(source);
                let found = backlinks(&registry, &path).map_err(|error| error.to_string());
                let broken = check(&document, &path, &registry).map_or_else(
                    |_| HashSet::new(),
                    |list| list.into_iter().map(|link| link.dest).collect(),
                );
                Checked {
                    serial,
                    path,
                    backlinks: found,
                    broken,
                }
            }),
            move |checked| match checked {
                Some(checked) => links(LinkMessage::Checked(id, Arc::new(checked))),
                None => links(LinkMessage::Checked(
                    id,
                    Arc::new(Checked {
                        serial,
                        path: PathBuf::new(),
                        backlinks: Err("無法啟動背景工作".to_owned()),
                        broken: HashSet::new(),
                    }),
                )),
            },
        )
    }

    pub(super) fn checked(&mut self, id: TabId, checked: Arc<Checked>) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        if !same_path(tab.path(), &checked.path) {
            return;
        }
        let newer = self
            .links
            .shown
            .get(&id)
            .is_none_or(|shown| shown.serial < checked.serial);
        if !newer {
            return;
        }
        if let Some(loaded) = tab.content.loaded_mut() {
            loaded.page.set_broken(checked.broken.clone());
        }
        self.links.shown.insert(id, checked);
    }

    pub(in crate::browser) fn shown_backlinks(&self, id: TabId) -> Option<&Checked> {
        let tab = self.tabs.iter().find(|tab| tab.id == id)?;
        self.links
            .shown
            .get(&id)
            .map(Arc::as_ref)
            .filter(|shown| same_path(&shown.path, tab.path()))
    }
}

impl Browser {
    fn forget(&mut self, id: TabId) {
        self.links.shown.remove(&id);
        if let Some(loaded) = self
            .tabs
            .iter_mut()
            .find(|tab| tab.id == id)
            .and_then(|tab| tab.content.loaded_mut())
            && loaded.page.has_broken()
        {
            loaded.page.set_broken(HashSet::new());
        }
    }
}
