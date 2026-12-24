mod command;
mod entries;

use iced::{Task, clipboard};
use voile_core::document::SourceRange;
use voile_core::graph::BrokenTarget;
use voile_core::markup::{self, Style, TextEdit, apply_edits};
use voile_core::privacy;

use super::lock::LOCKED;
use super::update::unless_typing;
use super::{Browser, Message};
use crate::editor;
use crate::i18n::Phrase;

pub(crate) use command::EditCommand;

const CANNOT_PRIVATE: &str = "這段選取無法防窺：碰到程式碼區塊、或跨過表格儲存格等無法包起來的位置";
const HEADING_PRIVATE: &str = "標題不能使用防窺";
const CANNOT_STYLE: &str = "這段選取無法套用格式：會和連結、程式碼或防窺交錯";
const QUERY_LIMIT: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MarkMessage {
    PrivateKey,
    Private,
    Style(Style),
    Copy,
    Search,
    InEditor(EditCommand),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Toggle {
    pub(crate) on: bool,
    pub(crate) able: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct TextActions {
    pub(crate) private: Toggle,
    pub(crate) strong: Toggle,
    pub(crate) emphasis: Toggle,
}

#[derive(Debug, Default)]
pub(crate) struct Marking {
    actions: Option<TextActions>,
    broken: Option<BrokenTarget>,
}

pub(crate) fn marking(message: MarkMessage) -> Message {
    Message::Mark(message)
}

impl Browser {
    pub(super) fn mark(&mut self, message: MarkMessage) -> Task<Message> {
        self.organizer.close_context();
        match message {
            MarkMessage::PrivateKey => unless_typing(|| Task::done(marking(MarkMessage::Private))),
            MarkMessage::Private => self.toggle_private(),
            MarkMessage::Style(style) => self.rewrite_selection(
                |text, ranges| markup::toggle_style(text, ranges, style),
                CANNOT_STYLE,
            ),
            MarkMessage::Copy => match self.selected_text() {
                Some(text) => clipboard::write(text),
                None => Task::none(),
            },
            MarkMessage::Search => match self.selected_text().and_then(|text| query_of(&text)) {
                Some(query) => self.start_search(query),
                None => Task::none(),
            },
            MarkMessage::InEditor(command) => self.run_in_editor(command),
        }
    }

    pub(super) fn prepare_repair(&mut self, link: Option<(usize, usize)>) {
        self.marking.broken = link.and_then(|(block, link)| {
            let tab = self.active_tab()?;
            let dest = tab.content.loaded()?.page.links(block).get(link)?;
            self.broken_target(tab.id, dest)
        });
    }

    pub(super) fn prepare_text_actions(&mut self) {
        let actions = self.selection_sources().map(|(text, ranges)| {
            let able = !self.active_locked();
            let toggle = |on: bool, edits: Option<Vec<TextEdit>>| Toggle {
                on,
                able: able && edits.is_some(),
            };
            let style = |style| {
                toggle(
                    markup::has_style(&text, &ranges, style),
                    markup::toggle_style(&text, &ranges, style),
                )
            };
            TextActions {
                private: toggle(
                    privacy::is_private(&text, &ranges),
                    privacy::toggle_private(&text, &ranges),
                ),
                strong: style(Style::Strong),
                emphasis: style(Style::Emphasis),
            }
        });
        self.marking.actions = actions;
    }

    fn toggle_private(&mut self) -> Task<Message> {
        let Some(loaded) = self.active_tab().and_then(|tab| tab.content.loaded()) else {
            return Task::none();
        };
        if loaded.editor.is_editing() {
            if !self.active_locked() && loaded.editor.is_in_heading(&loaded.document) {
                self.status = Some(Phrase::pending(HEADING_PRIVATE));
                return Task::none();
            }
            return self.edit(editor::Message::TogglePrivate);
        }
        let refusal = match self.selection_sources() {
            Some((text, ranges)) if privacy::in_headings(&text, &ranges) => HEADING_PRIVATE,
            _ => CANNOT_PRIVATE,
        };
        self.rewrite_selection(privacy::toggle_private, refusal)
    }

    fn rewrite_selection(
        &mut self,
        toggle: impl FnOnce(&str, &[SourceRange]) -> Option<Vec<TextEdit>>,
        refusal: &str,
    ) -> Task<Message> {
        let Some((text, ranges)) = self.selection_sources() else {
            return Task::none();
        };
        if self.active_locked() {
            self.status = Some(Phrase::pending(LOCKED));
            return Task::none();
        }
        if let Some(edits) = toggle(&text, &ranges) {
            self.edit(editor::Message::Retext(apply_edits(&text, &edits)))
        } else {
            self.status = Some(Phrase::pending(refusal.to_owned()));
            Task::none()
        }
    }

    fn selection_sources(&self) -> Option<(String, Vec<SourceRange>)> {
        let loaded = self.active_tab()?.content.loaded()?;
        let blocks = loaded.document.blocks();
        let ranges: Vec<SourceRange> = loaded
            .page
            .selection_sources()
            .into_iter()
            .filter_map(|(block, range)| {
                let start = blocks.get(block)?.range().start;
                Some(SourceRange::new(start + range.start, start + range.end))
            })
            .collect();
        (!ranges.is_empty()).then(|| (loaded.document.source().to_owned(), ranges))
    }
}

pub(super) fn query_of(text: &str) -> Option<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let joined: String = words.join(" ").chars().take(QUERY_LIMIT).collect();
    let joined = joined.trim();
    if joined.is_empty() {
        None
    } else if words.len() > 1 && !joined.contains(['「', '」']) {
        Some(format!("「{joined}」"))
    } else {
        Some(joined.to_owned())
    }
}
