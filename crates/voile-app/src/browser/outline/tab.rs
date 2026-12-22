use std::path::PathBuf;

use iced::Task;
use voile_core::session::OutlineTabState;
use voile_core::watch::same_path;

use super::OutlinePage;
use crate::browser::tab::Tab;
use crate::browser::{Browser, Go, Message};

impl Browser {
    pub(super) fn open_outline_tab(&mut self, folder: PathBuf) -> Task<Message> {
        if let Some(page) = self.outline_page_mut() {
            if !same_path(&page.folder, &folder) {
                *page = OutlinePage {
                    serial: page.serial,
                    ..OutlinePage::new(folder)
                };
            }
            let id = self.outline_tab().map(|tab| tab.id);
            let listed = self.refresh_outline();
            let shown = match id {
                Some(id) if self.active != Some(id) => self.activate(id),
                _ => Task::none(),
            };
            return Task::batch([listed, shown]);
        }
        let id = self.new_tab_id();
        let serial = self.new_serial();
        let at = self
            .active
            .and_then(|active| self.tab_index(active))
            .map_or(self.tabs.len(), |index| index + 1);
        self.tabs
            .insert(at, Tab::outline(id, serial, OutlinePage::new(folder)));
        let listed = self.refresh_outline();
        let shown = if self.active.is_some() {
            self.leave_then(Go::Activate(id))
        } else {
            self.active = Some(id);
            self.show_active(true)
        };
        Task::batch([listed, shown])
    }

    pub(in crate::browser) fn outline_tab_state(&self) -> Option<OutlineTabState> {
        let tab = self.outline_tab()?;
        let page = tab.outline_page()?;
        let mut collapsed: Vec<_> = page.collapsed.iter().cloned().collect();
        collapsed.sort();
        Some(OutlineTabState {
            position: self.tab_index(tab.id)?,
            active: self.active == Some(tab.id),
            folder: page.folder.clone(),
            collapsed,
            filter: page.filter.clone(),
            archived: page.include_archived,
        })
    }

    pub(in crate::browser) fn restore_outline_tab(&mut self, state: OutlineTabState) {
        let id = self.new_tab_id();
        let serial = self.new_serial();
        let at = state.position.min(self.tabs.len());
        let page = OutlinePage {
            collapsed: state.collapsed.into_iter().collect(),
            filter: state.filter,
            include_archived: state.archived,
            ..OutlinePage::new(state.folder)
        };
        self.tabs.insert(at, Tab::outline(id, serial, page));
        if state.active || self.active.is_none() {
            self.active = Some(id);
        }
    }
}
