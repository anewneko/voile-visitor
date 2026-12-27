use std::sync::Arc;

use iced::Task;
use voile_core::watch::{Observation, same_path};

use super::Change;
use crate::browser::tab::{Tab, TabId};
use crate::browser::{Browser, Message};
use crate::editor;
use crate::i18n::split::Split;
use crate::render::PageLayout;

impl Browser {
    fn twin(&self, id: TabId) -> Option<&Tab> {
        let [left, right] = self.split_tabs()?;
        let other = if id == left {
            right
        } else if id == right {
            left
        } else {
            return None;
        };
        let path = self.tab(id).filter(|tab| tab.is_document())?.path();
        self.tab(other)
            .filter(|tab| tab.is_document() && same_path(tab.path(), path))
    }

    pub(in crate::browser) fn is_held_by_twin(&self, id: TabId) -> bool {
        self.twin(id).is_some_and(Tab::is_modified)
            && self.tab(id).is_some_and(|tab| !tab.is_modified())
    }

    pub(in crate::browser) fn waits_for_twin(
        &mut self,
        id: TabId,
        message: &editor::Message,
    ) -> bool {
        let held = message.changes_text() && self.is_held_by_twin(id);
        if held {
            self.status = Some(Split::HeldByTwin.into());
        }
        held
    }

    pub(in crate::browser) fn update_twin(
        &self,
        saved: TabId,
        written: Observation,
    ) -> Task<Message> {
        match self.twin(saved).filter(|twin| !twin.is_modified()) {
            Some(twin) => self.reflow(Change::Refresh(twin.id, Arc::new(written))),
            None => Task::none(),
        }
    }

    pub(super) fn refresh_twin(
        &mut self,
        id: TabId,
        written: &Arc<Observation>,
        layouts: &[(TabId, PageLayout)],
    ) -> Task<Message> {
        let status = self.status.clone();
        let top = layouts
            .iter()
            .find(|(tab, _)| *tab == id)
            .and_then(|(_, layout)| layout.top_block());
        let refreshed = self.react(id, written, Some(top));
        self.status = status;
        refreshed
    }
}
