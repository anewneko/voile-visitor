use iced::Task;
use voile_core::library::Metadata;
use voile_core::tags::{self, TagError};

use crate::browser::tab::{Loaded, Tab};
use crate::browser::{Browser, Message};
use crate::editor;
use crate::i18n::Quoted;
use crate::i18n::split::Split;
use crate::i18n::tagging::Notice;

pub(in crate::browser) struct Target {
    pub(in crate::browser) metadata: Metadata,
    pub(in crate::browser) enabled: bool,
}

struct Outcome {
    written: Notice,
    unsaved: Notice,
    unchanged: Notice,
}

impl Browser {
    pub(in crate::browser) fn tag_target(&self, tab: &Tab) -> Option<Target> {
        let loaded = self.taggable(tab)?;
        Some(Target {
            metadata: Metadata::parse(loaded.document.source()),
            enabled: loaded.prompt.is_none(),
        })
    }

    fn taggable<'a>(&self, tab: &'a Tab) -> Option<&'a Loaded> {
        let loaded = tab.content.loaded()?;
        self.libraries.registry()?.library_of(tab.path())?;
        Some(loaded)
    }

    pub(super) fn add_tags(&mut self, tags: &[String]) -> Task<Message> {
        let names = || Quoted(tags.to_vec());
        self.retag(
            |source| tags::add(source, tags).map(|retagged| retagged.text),
            Outcome {
                written: Notice::Added { tags: names() },
                unsaved: Notice::AddedUnsaved { tags: names() },
                unchanged: Notice::AlreadyAdded { tags: names() },
            },
        )
    }

    pub(super) fn remove_tag(&mut self, tag: &str) -> Task<Message> {
        let tag = [tag.to_owned()];
        let tags = Quoted(tag.to_vec());
        self.retag(
            |source| tags::remove(source, &tag).map(|retagged| retagged.text),
            Outcome {
                written: Notice::Removed { tags: tags.clone() },
                unsaved: Notice::RemovedUnsaved { tags: tags.clone() },
                unchanged: Notice::NothingToRemove { tags },
            },
        )
    }

    pub(super) fn toggle_archived(&mut self) -> Task<Message> {
        let Some(archived) = self
            .active_tab()
            .and_then(|tab| self.tag_target(tab))
            .map(|target| target.metadata.archived)
        else {
            return Task::none();
        };
        let outcome = if archived {
            Outcome {
                written: Notice::Unarchived,
                unsaved: Notice::UnarchivedUnsaved,
                unchanged: Notice::NotArchived,
            }
        } else {
            Outcome {
                written: Notice::Archived,
                unsaved: Notice::ArchivedUnsaved,
                unchanged: Notice::AlreadyArchived,
            }
        };
        self.retag(|source| tags::set_archived(source, !archived), outcome)
    }

    fn retag(
        &mut self,
        change: impl FnOnce(&str) -> Result<Option<String>, TagError>,
        outcome: Outcome,
    ) -> Task<Message> {
        let Some((tab, loaded)) = self
            .active_tab()
            .and_then(|tab| Some((tab, self.taggable(tab)?)))
        else {
            return Task::none();
        };
        if loaded.prompt.is_some() {
            return Task::none();
        }
        let id = tab.id;
        if self.is_held_by_twin(id) {
            self.status = Some(Split::HeldByTwin.into());
            return Task::none();
        }
        let unsaved = loaded.editor.is_modified();
        let text = match change(loaded.document.source()) {
            Ok(Some(text)) => text,
            Ok(None) => {
                self.status = Some(outcome.unchanged.into());
                return Task::none();
            }
            Err(error) => {
                let error = error.into();
                self.status = Some(Notice::Failed { error }.into());
                return Task::none();
            }
        };
        let edited = self.edit(editor::Message::Retext(text));
        if unsaved {
            self.status = Some(outcome.unsaved.into());
            return edited;
        }
        let saved = self.save(id, false);
        let written = self
            .tabs
            .iter()
            .find(|tab| tab.id == id)
            .is_some_and(|tab| !tab.is_modified());
        if written {
            self.status = Some(outcome.written.into());
        }
        Task::batch([edited, saved])
    }
}
