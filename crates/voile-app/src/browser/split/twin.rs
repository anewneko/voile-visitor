use iced::Task;
use voile_core::watch::same_path;

use super::Change;
use crate::browser::tab::{Tab, TabId};
use crate::browser::{Browser, Message};
use crate::editor;
use crate::i18n::Phrase;
use crate::render::PageLayout;

pub(in crate::browser) const HELD_BY_TWIN: &str =
    "同一個檔案在另一邊有未存的變更，儲存後這一邊才能編輯";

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
            self.status = Some(Phrase::pending(HELD_BY_TWIN));
        }
        held
    }

    pub(in crate::browser) fn update_twin(&self, saved: TabId) -> Task<Message> {
        match self.twin(saved).filter(|twin| !twin.is_modified()) {
            Some(twin) => self.reflow(Change::Refresh(twin.id)),
            None => Task::none(),
        }
    }

    pub(super) fn refresh_twin(
        &mut self,
        id: TabId,
        layouts: &[(TabId, PageLayout)],
    ) -> Task<Message> {
        let status = self.status.clone();
        let top = layouts
            .iter()
            .find(|(tab, _)| *tab == id)
            .and_then(|(_, layout)| layout.top_block());
        let refreshed = self.check_tab(id, Some(top));
        self.status = status;
        refreshed.unwrap_or_else(Task::none)
    }
}
