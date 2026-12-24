use voile_core::markup::Style;

use super::{MarkMessage, Toggle, marking};
use crate::browser::links::{LinkMessage, RepairMessage};
use crate::browser::menu::Entry;
use crate::browser::{Browser, Message};
use crate::i18n::menu::TextMenu;

pub(crate) const PRIVATE_KEY: &str = "Ctrl+Shift+P";

impl Browser {
    pub(in crate::browser) fn repair_entries(&self) -> Vec<Entry<Message>> {
        let Some(target) = &self.marking.broken else {
            return Vec::new();
        };
        let open = RepairMessage::Open {
            target: target.clone(),
            from_list: false,
        };
        vec![Entry::item(
            TextMenu::RepairLink,
            None,
            Some(Message::Links(LinkMessage::Repair(open))),
        )]
    }

    pub(in crate::browser) fn text_entries(&self) -> Vec<Entry<Message>> {
        let selected = self
            .active_tab()
            .and_then(|tab| tab.content.loaded())
            .is_some_and(|loaded| loaded.page.has_selection());
        if !selected {
            return Vec::new();
        }
        let actions = self.marking.actions.unwrap_or_default();
        vec![
            Entry::item(
                TextMenu::Copy,
                Some("Ctrl+C"),
                Some(marking(MarkMessage::Copy)),
            ),
            Entry::item(
                TextMenu::SearchSelection,
                None,
                Some(marking(MarkMessage::Search)),
            ),
            Entry::Separator,
            toggle_entry(
                actions.private,
                (TextMenu::Private, TextMenu::NotPrivate),
                Some(PRIVATE_KEY),
                MarkMessage::Private,
            ),
            toggle_entry(
                actions.strong,
                (TextMenu::Bold, TextMenu::NotBold),
                None,
                MarkMessage::Style(Style::Strong),
            ),
            toggle_entry(
                actions.emphasis,
                (TextMenu::Italic, TextMenu::NotItalic),
                None,
                MarkMessage::Style(Style::Emphasis),
            ),
        ]
    }
}

fn toggle_entry(
    toggle: Toggle,
    (add, remove): (TextMenu, TextMenu),
    key: Option<&'static str>,
    message: MarkMessage,
) -> Entry<Message> {
    let label = if toggle.on { remove } else { add };
    Entry::item(label, key, toggle.able.then(|| marking(message)))
}
