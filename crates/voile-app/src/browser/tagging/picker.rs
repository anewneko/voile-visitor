use iced::Task;
use iced::widget::scrollable::AbsoluteOffset;
use iced::widget::{Id, operation};
use voile_core::library::tag_key;

use super::offer::Offer;
use crate::browser::tab::TabId;
use crate::browser::{Browser, Message};

pub(super) const ROW_HEIGHT: f32 = 28.0;
pub(super) const LIST_HEIGHT: f32 = ROW_HEIGHT * 10.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Choice {
    Typed,
    Tag(String),
}

#[derive(Debug)]
pub(crate) struct Picker {
    pub(super) tab: TabId,
    serial: u64,
    pub(in crate::browser) input: String,
    kept: Vec<String>,
    chosen: Option<Choice>,
    pub(super) composing: bool,
    offset: f32,
}

impl Picker {
    pub(super) fn is_chosen(&self, choice: &Choice) -> bool {
        match (&self.chosen, choice) {
            (Some(Choice::Typed), Choice::Typed) => true,
            (Some(Choice::Tag(chosen)), Choice::Tag(tag)) => tag_key(chosen) == tag_key(tag),
            _ => false,
        }
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "標籤數遠小於 f32 能精確表示的範圍"
    )]
    fn reveal(&mut self, row: usize) {
        let top = row as f32 * ROW_HEIGHT;
        let lowest = top + ROW_HEIGHT - LIST_HEIGHT;
        self.offset = self.offset.clamp(lowest.max(0.0), top);
    }
}

pub(in crate::browser) fn input_id() -> Id {
    Id::new("browser-tag-input")
}

pub(super) fn list_id() -> Id {
    Id::new("tag-picker-list")
}

fn scroll_list(y: f32) -> Task<Message> {
    operation::scroll_to(list_id(), AbsoluteOffset { x: 0.0, y })
}

impl Offer {
    fn choices(&self) -> Vec<Choice> {
        let typed = (!self.fresh.is_empty()).then_some(Choice::Typed);
        typed
            .into_iter()
            .chain(self.rows.iter().map(|row| Choice::Tag(row.name.clone())))
            .collect()
    }
}

impl Browser {
    pub(in crate::browser) fn tag_offer(&self) -> Option<(&Picker, Offer)> {
        let picker = self.tagging.picker.as_ref()?;
        let held = self.tag_target(self.tab(picker.tab)?)?.metadata.tags;
        let offer = Offer::new(&self.tagging.list, &picker.kept, &held, &picker.input);
        Some((picker, offer))
    }

    pub(super) fn open_picker(&mut self) -> Task<Message> {
        let Some((tab, serial, kept)) = self.active_tab().and_then(|tab| {
            let target = self.tag_target(tab).filter(|target| target.enabled)?;
            Some((tab.id, tab.serial, target.metadata.tags))
        }) else {
            return Task::none();
        };
        self.completion.close();
        self.close_menus();
        self.tagging.picker = Some(Picker {
            tab,
            serial,
            input: String::new(),
            kept,
            chosen: None,
            composing: false,
            offset: 0.0,
        });
        operation::focus(input_id())
    }

    pub(super) fn close_picker(&mut self) -> Task<Message> {
        self.tagging.close();
        self.focus_editor()
    }

    pub(in crate::browser) fn escape_picker(&mut self) -> Task<Message> {
        match &self.tagging.picker {
            Some(picker) if picker.composing => Task::none(),
            _ => self.close_picker(),
        }
    }

    pub(in crate::browser) fn sync_tag_picker(&mut self) {
        let covered = self.dialog.is_some()
            || self.menu
            || self.organizer.context_open()
            || self.tab_menu.is_open()
            || self.sidebar.menu.is_open();
        let current = self.active_tab().filter(|_| !covered).and_then(|tab| {
            let target = self.tag_target(tab)?;
            target.enabled.then_some((tab.id, tab.serial))
        });
        if self
            .tagging
            .picker
            .as_ref()
            .is_some_and(|picker| Some((picker.tab, picker.serial)) != current)
        {
            self.tagging.close();
        }
    }

    pub(super) fn type_tag(&mut self, input: String) -> Task<Message> {
        let Some(picker) = &mut self.tagging.picker else {
            return Task::none();
        };
        picker.input = input;
        picker.chosen = None;
        picker.offset = 0.0;
        scroll_list(0.0)
    }

    pub(super) fn step_tag(&mut self, forward: bool) -> Task<Message> {
        let Some((picker, offer)) = self.tag_offer() else {
            return Task::none();
        };
        let choices = offer.choices();
        let at = choices.iter().position(|choice| picker.is_chosen(choice));
        let next = match at {
            Some(at) if forward => (at + 1) % choices.len().max(1),
            Some(at) => at.checked_sub(1).unwrap_or(choices.len() - 1),
            None if forward => 0,
            None => choices.len().saturating_sub(1),
        };
        let Some(choice) = choices.get(next).cloned() else {
            return Task::none();
        };
        let row = next.checked_sub(choices.len() - offer.rows.len());
        let Some(picker) = &mut self.tagging.picker else {
            return Task::none();
        };
        picker.chosen = Some(choice);
        if let Some(row) = row {
            picker.reveal(row);
        }
        scroll_list(picker.offset)
    }

    pub(super) fn submit_tag(&mut self) -> Task<Message> {
        let chosen = self.tag_offer().and_then(|(picker, offer)| {
            let mut choices = offer.choices().into_iter();
            choices.find(|choice| picker.is_chosen(choice))
        });
        self.pick_tag(chosen.unwrap_or(Choice::Typed))
    }

    pub(super) fn pick_tag(&mut self, choice: Choice) -> Task<Message> {
        let Some((_, offer)) = self.tag_offer() else {
            return Task::none();
        };
        let changed = match choice {
            Choice::Typed if offer.typed.is_empty() => Task::none(),
            Choice::Typed => {
                let cleared = self.type_tag(String::new());
                Task::batch([cleared, self.keep_and_add(&offer.typed)])
            }
            Choice::Tag(tag) => {
                let key = tag_key(&tag);
                let held = |row: &super::offer::Offered| row.held && tag_key(&row.name) == key;
                if offer.rows.iter().any(held) {
                    self.remove_tag(&tag)
                } else {
                    self.keep_and_add(&[tag])
                }
            }
        };
        let typing = operation::focus(input_id()).chain(operation::select_all(input_id()));
        Task::batch([changed, typing])
    }

    fn keep_and_add(&mut self, tags: &[String]) -> Task<Message> {
        if let Some(picker) = &mut self.tagging.picker {
            picker.kept.extend_from_slice(tags);
        }
        self.add_tags(tags)
    }

    pub(super) fn set_composing(&mut self, composing: bool) {
        if let Some(picker) = &mut self.tagging.picker {
            picker.composing = composing;
        }
    }

    pub(super) fn tags_scrolled(&mut self, offset: f32) {
        if let Some(picker) = &mut self.tagging.picker {
            picker.offset = offset;
        }
    }
}

pub(super) fn keep_typing() -> Task<Message> {
    operation::is_focused(input_id()).then(|focused| {
        if focused {
            Task::none()
        } else {
            operation::focus(input_id())
        }
    })
}
