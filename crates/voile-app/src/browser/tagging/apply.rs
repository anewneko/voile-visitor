use iced::Task;
use voile_core::library::Metadata;
use voile_core::tags::{self, TagError};

use crate::browser::tab::{Loaded, Tab};
use crate::browser::{Browser, Message};
use crate::editor;

const SEPARATORS: [char; 3] = [',', '，', '、'];

pub(in crate::browser) struct Target<'a> {
    pub(in crate::browser) metadata: Metadata,
    pub(in crate::browser) enabled: bool,
    pub(in crate::browser) input: &'a str,
}

impl Browser {
    pub(in crate::browser) fn tag_target(&self) -> Option<Target<'_>> {
        let (_, loaded) = self.taggable()?;
        Some(Target {
            metadata: Metadata::parse(loaded.document.source()),
            enabled: loaded.prompt.is_none(),
            input: &self.tagging.input,
        })
    }

    fn taggable(&self) -> Option<(&Tab, &Loaded)> {
        let tab = self.active_document()?;
        let loaded = tab.content.loaded()?;
        self.libraries.registry()?.library_of(tab.path())?;
        Some((tab, loaded))
    }

    pub(super) fn add_typed_tags(&mut self) -> Task<Message> {
        let words: Vec<String> = self
            .tagging
            .input
            .split(|c: char| c.is_whitespace() || SEPARATORS.contains(&c))
            .map(|word| word.trim_start_matches('#'))
            .filter(|word| !word.is_empty())
            .map(str::to_owned)
            .collect();
        if words.is_empty() || self.taggable().is_none() {
            return Task::none();
        }
        self.tagging.input.clear();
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
        let Some(archived) = self.tag_target().map(|target| target.metadata.archived) else {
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
        let Some((tab, loaded)) = self.taggable() else {
            return Task::none();
        };
        if loaded.prompt.is_some() {
            return Task::none();
        }
        let id = tab.id;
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
