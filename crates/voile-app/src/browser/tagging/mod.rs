mod apply;
mod view;

use std::fmt;
use std::sync::Arc;

use iced::Task;
use iced::widget::{Id, combo_box};
use voile_core::library::Scope;
use voile_core::tags::{TagList, list_tags};

use super::search::in_background;
use super::{Browser, Message};
pub(in crate::browser) use view::badge;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TagMessage {
    Input(String),
    Submit,
    Remove(String),
    ToggleArchived,
    Filter(String),
    Listed(u64, Arc<TagList>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TagOption {
    pub(crate) name: String,
    documents: usize,
}

impl fmt::Display for TagOption {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}（{}）", self.name, self.documents)
    }
}

#[derive(Debug, Default)]
pub(crate) struct Tagging {
    list: Arc<TagList>,
    options: combo_box::State<TagOption>,
    serial: u64,
}

impl Tagging {
    pub(crate) fn list(&self) -> &TagList {
        &self.list
    }

    pub(crate) fn options(&self) -> &combo_box::State<TagOption> {
        &self.options
    }

    pub(crate) fn reset_options(&mut self) {
        let options = self
            .list
            .tags
            .iter()
            .map(|tag| TagOption {
                name: tag.name.clone(),
                documents: tag.documents,
            })
            .collect();
        self.options = combo_box::State::new(options);
    }
}

pub(in crate::browser) fn input_id(focused: bool) -> Id {
    Id::new(if focused {
        "browser-tag-input"
    } else {
        "browser-tag-input-other"
    })
}

impl Browser {
    pub(super) fn tagging(&mut self, message: TagMessage) -> Task<Message> {
        match message {
            TagMessage::Input(text) => {
                if let Some(tab) = self.active_tab_mut() {
                    tab.tag_input = text;
                }
                Task::none()
            }
            TagMessage::Submit => self.add_typed_tags(),
            TagMessage::Remove(tag) => self.remove_tag(tag),
            TagMessage::ToggleArchived => self.toggle_archived(),
            TagMessage::Filter(tag) => self.search_by_tag(tag),
            TagMessage::Listed(serial, list) => {
                if serial == self.tagging.serial {
                    self.tagging.list = list;
                    self.tagging.reset_options();
                }
                Task::none()
            }
        }
    }

    pub(in crate::browser) fn refresh_tags(&mut self) -> Task<Message> {
        let Some(registry) = self.libraries.registry().cloned() else {
            return Task::none();
        };
        self.tagging.serial += 1;
        let serial = self.tagging.serial;
        Task::perform(
            in_background(move || list_tags(&registry, &Scope::All, false)),
            move |list| {
                Message::Tagging(TagMessage::Listed(
                    serial,
                    Arc::new(list.unwrap_or_default()),
                ))
            },
        )
    }
}
