use iced::widget::{row, text, tooltip};
use iced::{Center, Element};
use voile_core::library::{Access, LibraryEntry, LibraryId};

use super::{Libraries, LibraryMessage};
use crate::browser::view::hint;
use crate::browser::{Browser, Message};
use crate::i18n::Phrase;
use crate::i18n::library::{AccessSwitch, Notice};
use crate::theme;

fn tip(access: Access) -> AccessSwitch {
    match access {
        Access::Hidden => AccessSwitch::HiddenTip,
        Access::ReadOnly => AccessSwitch::ReadOnlyTip,
        Access::Editable => AccessSwitch::EditableTip,
    }
}

impl Libraries {
    pub(crate) fn access(&self, entry: &LibraryEntry) -> Access {
        self.registry
            .as_ref()
            .map_or_else(Access::default, |registry| registry.access(entry))
    }
}

impl Browser {
    pub(super) fn access_switch(&self, entry: &LibraryEntry) -> Element<'_, Message> {
        let access = self.libraries.access(entry);
        let chosen = Access::ALL
            .iter()
            .position(|option| *option == access)
            .unwrap_or_default();
        let options = Access::ALL.map(|access| {
            let id = entry.id().clone();
            (
                Phrase::from(access).to_string(),
                Message::Library(LibraryMessage::SetAccess(id, access)),
            )
        });
        let switch = theme::segments(options, chosen, |index, part| {
            tooltip(
                part,
                hint(tip(Access::ALL[index])),
                tooltip::Position::Bottom,
            )
            .into()
        });
        row![text(AccessSwitch::Label).size(13), switch]
            .spacing(8)
            .align_y(Center)
            .into()
    }

    pub(super) fn set_library_access(&mut self, id: &LibraryId, access: Access) {
        let libraries = &mut self.libraries;
        let Some(registry) = &mut libraries.registry else {
            return;
        };
        match registry.set_access(id, access) {
            Ok(Some(entry)) => {
                libraries.problem = None;
                self.status = Some(
                    Notice::AccessChanged {
                        name: entry.name(),
                        access: registry.access(&entry).into(),
                    }
                    .into(),
                );
            }
            Ok(None) => {
                self.status = Some(Notice::AccessGone.into());
            }
            Err(error) => {
                let error = error.into();
                let problem = Phrase::from(Notice::AccessNotChanged { error });
                libraries.problem = Some(problem.clone());
                self.status = Some(problem);
            }
        }
    }
}
