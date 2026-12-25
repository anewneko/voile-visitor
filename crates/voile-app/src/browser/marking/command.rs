use std::sync::Arc;

use iced::widget::text_editor::{Action, Edit};
use iced::{Task, clipboard};

use super::{MarkMessage, marking};
use crate::browser::menu::Entry;
use crate::browser::tab::Loaded;
use crate::browser::{Browser, Message};
use crate::editor;
use crate::i18n::menu::TextMenu;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EditCommand {
    Cut,
    Copy,
    Paste,
    SelectAll,
}

fn acting(action: Action) -> editor::Message {
    editor::Message::Action(action)
}

impl Browser {
    pub(in crate::browser) fn editor_entries(&self) -> Vec<Entry<Message>> {
        let editing = self.editing_page();
        let selected = editing.is_some_and(|loaded| loaded.editor.has_selection());
        let changeable = self.editor_is_changeable();
        let answered = editing.is_some_and(|loaded| loaded.prompt.is_none());
        [
            (
                TextMenu::Cut,
                "Ctrl+X",
                EditCommand::Cut,
                changeable && selected,
            ),
            (TextMenu::Copy, "Ctrl+C", EditCommand::Copy, selected),
            (TextMenu::Paste, "Ctrl+V", EditCommand::Paste, changeable),
            (
                TextMenu::SelectAll,
                "Ctrl+A",
                EditCommand::SelectAll,
                answered,
            ),
        ]
        .map(|(label, keys, command, able)| {
            let message = marking(MarkMessage::InEditor(command));
            Entry::item(label, Some(keys), able.then_some(message))
        })
        .into()
    }

    pub(super) fn run_in_editor(&mut self, command: EditCommand) -> Task<Message> {
        let ran = match command {
            EditCommand::Cut => self.cut(),
            EditCommand::Copy => self.editor_text().map_or_else(Task::none, clipboard::write),
            EditCommand::Paste => self.paste(),
            EditCommand::SelectAll => self.edit(acting(Action::SelectAll)),
        };
        self.focus_editor().chain(ran)
    }

    fn cut(&mut self) -> Task<Message> {
        let Some(text) = self.editor_text().filter(|_| self.editor_is_changeable()) else {
            return Task::none();
        };
        let edited = self.edit(acting(Action::Edit(Edit::Delete)));
        clipboard::write(text).chain(edited)
    }

    fn paste(&self) -> Task<Message> {
        let Some(id) = self.active.filter(|_| self.editor_is_changeable()) else {
            return Task::none();
        };
        clipboard::read().then(move |text| match text.filter(|text| !text.is_empty()) {
            Some(text) => {
                let paste = acting(Action::Edit(Edit::Paste(Arc::new(text))));
                Task::done(Message::On(id, Box::new(Message::Editor(paste))))
            }
            None => Task::none(),
        })
    }

    fn editing_page(&self) -> Option<&Loaded> {
        let loaded = self.active_tab()?.content.loaded()?;
        loaded.editor.is_editing().then_some(loaded)
    }

    fn editor_text(&self) -> Option<String> {
        self.editing_page()?.editor.selected_text()
    }

    fn editor_is_changeable(&self) -> bool {
        self.editing_page()
            .is_some_and(|loaded| loaded.prompt.is_none())
            && !self.active_locked()
            && self.active.is_some_and(|id| !self.is_held_by_twin(id))
    }
}
