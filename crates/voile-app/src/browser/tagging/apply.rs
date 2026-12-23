use iced::Task;
use voile_core::library::Metadata;
use voile_core::tags::{self, TagError};

use crate::browser::split::HELD_BY_TWIN;
use crate::browser::tab::{Loaded, Tab};
use crate::browser::{Browser, Message};
use crate::editor;

pub(in crate::browser) struct Target<'a> {
    pub(in crate::browser) metadata: Metadata,
    pub(in crate::browser) enabled: bool,
    pub(in crate::browser) input: &'a str,
}

impl Browser {
    pub(in crate::browser) fn tag_target<'a>(&self, tab: &'a Tab) -> Option<Target<'a>> {
        let loaded = self.taggable(tab)?;
        Some(Target {
            metadata: Metadata::parse(loaded.document.source()),
            enabled: loaded.prompt.is_none(),
            input: &tab.tag_input,
        })
    }

    fn taggable<'a>(&self, tab: &'a Tab) -> Option<&'a Loaded> {
        let loaded = tab.content.loaded()?;
        self.libraries.registry()?.library_of(tab.path())?;
        Some(loaded)
    }

    pub(super) fn add_typed_tags(&mut self) -> Task<Message> {
        let Some(tab) = self.active_tab().filter(|tab| self.taggable(tab).is_some()) else {
            return Task::none();
        };
        let words = tags::split_tags(&tab.tag_input);
        if words.is_empty() {
            return Task::none();
        }
        if let Some(tab) = self.active_tab_mut() {
            tab.tag_input.clear();
        }
        let names = quoted(&words);
        self.retag(
            |source| tags::add(source, &words).map(|retagged| retagged.text),
            &format!("已加上標籤{names}"),
            &format!("已經有標籤{names}"),
        )
    }

    pub(super) fn remove_tag(&mut self, tag: String) -> Task<Message> {
        let names = quoted(std::slice::from_ref(&tag));
        self.retag(
            |source| tags::remove(source, &[tag]).map(|retagged| retagged.text),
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
            self.status = Some(HELD_BY_TWIN.to_owned());
            return Task::none();
        }
        let unsaved = loaded.editor.is_modified();
        let text = match change(loaded.document.source()) {
            Ok(Some(text)) => text,
            Ok(None) => {
                self.status = Some(unchanged.to_owned());
                return Task::none();
            }
            Err(error) => {
                self.status = Some(format!("無法修改：{error}"));
                return Task::none();
            }
        };
        let edited = self.edit(editor::Message::Retext(text));
        if unsaved {
            self.status = Some(format!("{done}，存檔後才會寫入檔案"));
            return edited;
        }
        let saved = self.save(id, false);
        let written = self
            .tabs
            .iter()
            .find(|tab| tab.id == id)
            .is_some_and(|tab| !tab.is_modified());
        if written {
            self.status = Some(format!("{done}並寫入檔案"));
        }
        Task::batch([edited, saved])
    }
}

fn quoted(tags: &[String]) -> String {
    tags.iter()
        .flat_map(|tag| ["「", tag.as_str(), "」"])
        .collect()
}
