use std::path::PathBuf;

use iced::Task;
use voile_core::session::OutlineDialogState;
use voile_core::watch::same_path;

use super::OutlinePage;
use crate::browser::dialog::Dialog;
use crate::browser::{Browser, Message};

impl Browser {
    pub(super) fn open_outline_dialog(&mut self, folder: PathBuf) -> Task<Message> {
        let serial = self.outline.as_ref().map_or(0, |page| page.serial);
        if self
            .outline
            .as_ref()
            .is_none_or(|page| !same_path(&page.folder, &folder))
        {
            self.outline = Some(OutlinePage {
                serial,
                ..OutlinePage::new(folder)
            });
        }
        let shown = self.show_dialog(Dialog::Outline);
        Task::batch([shown, self.refresh_outline()])
    }

    pub(in crate::browser) fn outline_state(&self) -> Option<OutlineDialogState> {
        let page = self.outline.as_ref()?;
        let mut collapsed: Vec<_> = page.collapsed.iter().cloned().collect();
        collapsed.sort();
        Some(OutlineDialogState {
            folder: page.folder.clone(),
            collapsed,
            filter: page.filter.clone(),
            archived: page.include_archived,
        })
    }

    pub(in crate::browser) fn restore_outline(&mut self, state: Option<OutlineDialogState>) {
        self.outline = state.map(|state| OutlinePage {
            collapsed: state.collapsed.into_iter().collect(),
            filter: state.filter,
            include_archived: state.archived,
            ..OutlinePage::new(state.folder)
        });
    }
}
