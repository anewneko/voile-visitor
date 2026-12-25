mod anchored;
mod apply;
mod offer;
mod panel;
mod picker;
mod view;

use std::fmt;
use std::sync::Arc;

use iced::Task;
use iced::widget::combo_box;
use voile_core::library::Scope;
use voile_core::tags::{TagList, list_tags};

use super::search::in_background;
use super::{Browser, Message};
use crate::i18n::tagging as words;
pub(crate) use picker::Choice;
pub(in crate::browser) use picker::input_id;
use picker::{Picker, keep_typing};
pub(in crate::browser) use view::badge;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TagMessage {
    Open,
    Close,
    Input(String),
    Submit,
    Step { forward: bool },
    Pick(Choice),
    Composing(bool),
    KeepTyping,
    Scrolled(f32),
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
        let tag = words::Picker::Tag {
            name: self.name.clone(),
            documents: self.documents,
        };
        fmt::Display::fmt(&tag, formatter)
    }
}

#[derive(Debug, Default)]
pub(crate) struct Tagging {
    list: Arc<TagList>,
    options: combo_box::State<TagOption>,
    serial: u64,
    picker: Option<Picker>,
}

impl Tagging {
    pub(crate) fn is_open(&self) -> bool {
        self.picker.is_some()
    }

    pub(crate) fn close(&mut self) {
        self.picker = None;
    }

    #[cfg(test)]
    pub(crate) fn typed(&self) -> Option<&str> {
        self.picker.as_ref().map(|picker| picker.input.as_str())
    }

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

impl Browser {
    pub(super) fn tagging(&mut self, message: TagMessage) -> Task<Message> {
        match message {
            TagMessage::Open => self.open_picker(),
            TagMessage::Close => self.close_picker(),
            TagMessage::Input(text) => self.type_tag(text),
            TagMessage::Submit => self.submit_tag(),
            TagMessage::Step { forward } => self.step_tag(forward),
            TagMessage::Pick(choice) => self.pick_tag(choice),
            TagMessage::Composing(composing) => {
                self.set_composing(composing);
                Task::none()
            }
            TagMessage::KeepTyping => keep_typing(),
            TagMessage::Scrolled(offset) => {
                self.tags_scrolled(offset);
                Task::none()
            }
            TagMessage::Remove(tag) => self.remove_tag(&tag),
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
