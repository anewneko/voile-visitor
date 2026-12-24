use iced::widget::{column, container, row, text};
use iced::{Element, Task};
use voile_core::watch::same_path;

use super::dialog::{Dialog, DialogSize, frame};
use super::split::Change;
use super::tab::{Content, Tab, TabId};
use super::view::faded_text;
use super::{Browser, Message};
use crate::conflict::Prompt;
use crate::i18n::saving as words;
use crate::theme::{self, Kind, Shape};

const TEXT_SIZE: f32 = 14.0;

impl Tab {
    pub(crate) fn holds_unsaved(&self) -> bool {
        self.is_modified()
            || match &self.content {
                Content::Page(loaded) => matches!(
                    loaded.prompt,
                    Some(Prompt::DraftConflict { .. } | Prompt::Compare(_))
                ),
                Content::Missing { draft } => *draft,
                Content::Failed(_) | Content::Blank => false,
            }
    }
}

impl Browser {
    pub(super) fn close(&mut self, id: TabId) -> Task<Message> {
        self.remove_tabs(&[id])
    }

    pub(super) fn remove_tabs(&mut self, closing: &[TabId]) -> Task<Message> {
        if self.surviving_half(closing).is_some() {
            return self.reflow(Change::Close(closing.to_vec()));
        }
        self.drop_tabs(closing)
    }

    pub(super) fn drop_tabs(&mut self, closing: &[TabId]) -> Task<Message> {
        let stays = |tab: &Tab| !closing.contains(&tab.id);
        let next = self
            .active
            .and_then(|id| self.tab_index(id))
            .map_or(0, |at| {
                self.tabs[..at].iter().filter(|tab| stays(tab)).count()
            });
        let before = self.tabs.len();
        self.tabs.retain(stays);
        if self.tabs.len() == before {
            return Task::none();
        }
        self.dragging = self.dragging.filter(|id| !closing.contains(id));
        self.split = self.split.filter(|split| !closing.contains(&split.other));
        if self.active.is_some_and(|id| closing.contains(&id)) {
            let neighbour = self.tabs.get(next).or_else(|| self.tabs.last());
            self.active = neighbour.map(|tab| tab.id);
            if self.tabs.is_empty() {
                self.refresh_waiting_drafts();
            }
            return self.show_active(true);
        }
        if self.shows_blank() {
            self.refresh_waiting_drafts();
        }
        Task::none()
    }

    pub(super) fn others(&self, kept: TabId) -> Vec<TabId> {
        let others = self.tabs.iter().filter(|tab| tab.id != kept);
        others.map(|tab| tab.id).collect()
    }

    pub(super) fn saved_tabs(&self) -> Vec<TabId> {
        let saved = self.tabs.iter().filter(|tab| !tab.holds_unsaved());
        saved.map(|tab| tab.id).collect()
    }

    pub(super) fn request_close_tabs(&mut self, closing: Vec<TabId>) -> Task<Message> {
        if self.refuses_to_close(&closing) {
            return Task::none();
        }
        if self.count_unsaved(&closing) > 0 {
            return self.show_dialog(Dialog::CloseTabs(closing));
        }
        self.close_keeping_drafts(&closing)
    }

    pub(super) fn close_keeping_drafts(&mut self, closing: &[TabId]) -> Task<Message> {
        if matches!(self.dialog, Some(Dialog::CloseTabs(_))) {
            self.dialog = None;
        }
        if self.refuses_to_close(closing) {
            return Task::none();
        }
        let (modified, clean): (Vec<&Tab>, Vec<&Tab>) =
            self.tabs.iter().partition(|tab| tab.is_modified());
        let clean: Vec<TabId> = clean.iter().map(|tab| tab.id).collect();
        let modified: Vec<TabId> = modified
            .iter()
            .map(|tab| tab.id)
            .filter(|id| closing.contains(id))
            .collect();
        for id in clean {
            let _ = self.persist(id);
        }
        for id in modified {
            self.mark_dirty(id);
            if let Err(error) = self.persist(id) {
                self.status = Some(words::Draft::NoneClosed { error }.into());
                return Task::none();
            }
        }
        self.remove_tabs(closing)
    }

    fn count_unsaved(&self, closing: &[TabId]) -> usize {
        self.tabs
            .iter()
            .filter(|tab| closing.contains(&tab.id) && tab.holds_unsaved())
            .count()
    }

    fn refuses_to_close(&mut self, closing: &[TabId]) -> bool {
        let Some(name) = self.clashing_draft(closing) else {
            return false;
        };
        self.status = Some(words::Draft::Clashing { name }.into());
        true
    }

    fn clashing_draft(&self, closing: &[TabId]) -> Option<String> {
        let source = |tab: &Tab| {
            let loaded = tab.content.loaded()?;
            Some(loaded.document.source().to_owned())
        };
        self.tabs
            .iter()
            .filter(|tab| closing.contains(&tab.id) && tab.is_modified())
            .find(|tab| {
                self.tabs.iter().any(|other| {
                    other.id != tab.id
                        && same_path(other.path(), tab.path())
                        && (other.is_modified() || !closing.contains(&other.id))
                        && source(other).is_some_and(|text| Some(text) != source(tab))
                })
            })
            .map(Tab::title)
    }

    pub(super) fn close_tabs_view(&self, closing: &[TabId]) -> Element<'_, Message> {
        let unsaved = self.count_unsaved(closing);
        let actions = row![
            theme::button(words::Closing::Close, Shape::Medium, Kind::Primary)
                .on_press(Message::CloseTabs(closing.to_vec())),
            theme::button(words::Closing::Cancel, Shape::Medium, Kind::Secondary)
                .on_press(Message::CloseDialog),
        ]
        .spacing(8);
        let body = column![
            text(words::Closing::Question {
                count: closing.len()
            })
            .size(TEXT_SIZE),
            text(words::Closing::Unsaved { count: unsaved })
                .size(TEXT_SIZE)
                .style(faded_text),
            actions,
        ]
        .spacing(14);
        frame(
            words::Closing::Title,
            container(body).padding(24),
            DialogSize::Medium,
        )
    }
}
