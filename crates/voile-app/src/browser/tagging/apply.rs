use iced::Task;
use voile_core::library::Metadata;
use voile_core::tags::{self, TagError};

use crate::browser::split::HELD_BY_TWIN;
use crate::browser::tab::{Loaded, Tab};
use crate::browser::{Browser, Message};
use crate::editor;
use crate::i18n::Phrase;

pub(in crate::browser) struct Target {
    pub(in crate::browser) metadata: Metadata,
    pub(in crate::browser) enabled: bool,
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
        let names = quoted(tags);
        self.retag(
            |source| tags::add(source, tags).map(|retagged| retagged.text),
            &format!("已新增標籤{names}"),
            &format!("已經有標籤{names}"),
        )
    }

    pub(super) fn remove_tag(&mut self, tag: &str) -> Task<Message> {
        let tag = [tag.to_owned()];
        let names = quoted(&tag);
        self.retag(
            |source| tags::remove(source, &tag).map(|retagged| retagged.text),
            &format!("已移除標籤{names}"),
            &format!("沒有標籤{names}"),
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
        let (done, unchanged) = if archived {
            ("已取消歸檔", "這份文件沒有歸檔")
        } else {
            ("已歸檔", "這份文件已經歸檔")
        };
        self.retag(
            |source| tags::set_archived(source, !archived),
            done,
            unchanged,
        )
    }

    fn retag(
        &mut self,
        change: impl FnOnce(&str) -> Result<Option<String>, TagError>,
        done: &str,
        unchanged: &str,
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
            self.status = Some(Phrase::pending(HELD_BY_TWIN));
            return Task::none();
        }
        let unsaved = loaded.editor.is_modified();
        let text = match change(loaded.document.source()) {
            Ok(Some(text)) => text,
            Ok(None) => {
                self.status = Some(Phrase::pending(unchanged.to_owned()));
                return Task::none();
            }
            Err(error) => {
                self.status = Some(Phrase::pending(format!("無法修改：{error}")));
                return Task::none();
            }
        };
        let edited = self.edit(editor::Message::Retext(text));
        if unsaved {
            self.status = Some(Phrase::pending(format!("{done}，儲存後才會寫入檔案")));
            return edited;
        }
        let saved = self.save(id, false);
        let written = self
            .tabs
            .iter()
            .find(|tab| tab.id == id)
            .is_some_and(|tab| !tab.is_modified());
        if written {
            self.status = Some(Phrase::pending(format!("{done}並寫入檔案")));
        }
        Task::batch([edited, saved])
    }
}

pub(super) fn quoted(tags: &[String]) -> String {
    tags.iter()
        .flat_map(|tag| ["「", tag.as_str(), "」"])
        .collect()
}
