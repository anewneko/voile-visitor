use iced::widget::{operation, tooltip};
use iced::{Element, Task};
use voile_core::link::find_anchor;

use super::split::Change;
use super::tab::{Loaded, Tab, TabId};
use super::view::hint;
use super::{Browser, Message, lock};
use crate::editor::{self, EDITOR_ID};
use crate::i18n::Phrase;
use crate::render::PageLayout;
use crate::theme;

const EDITING: &str = "已切回編輯，點區塊即可編輯";
const SOURCE: &str = "原始文字：直接修改整份 Markdown（Ctrl+E 切到鎖定）";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Mode {
    #[default]
    Edit,
    Locked,
    Source,
}

impl Mode {
    pub(super) const ALL: [Self; 3] = [Self::Edit, Self::Locked, Self::Source];

    pub(super) fn stored(locked: bool, source: bool) -> Self {
        match (locked, source) {
            (true, _) => Self::Locked,
            (false, true) => Self::Source,
            (false, false) => Self::Edit,
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Edit => "編輯",
            Self::Locked => "鎖定",
            Self::Source => "原始文字",
        }
    }

    fn tip(self) -> &'static str {
        match self {
            Self::Edit => "點區塊就能編輯（鎖定時按 Ctrl+E 切回）",
            Self::Locked => "點區塊不會進入編輯（Ctrl+E）",
            Self::Source => "直接修改整份 Markdown 原文",
        }
    }
}

impl Browser {
    pub(super) fn mode_switch(tab: &Tab) -> Element<'_, Message> {
        let chosen = Mode::ALL
            .iter()
            .position(|mode| *mode == tab.mode)
            .unwrap_or_default();
        let parts = Mode::ALL.map(|mode| (mode.label(), Message::SetMode(mode)));
        theme::segments(parts, chosen, |index, part| {
            tooltip(
                part,
                hint(Mode::ALL[index].tip()),
                tooltip::Position::Bottom,
            )
            .into()
        })
    }

    pub(super) fn request_mode(&mut self, id: TabId, mode: Mode) -> Task<Message> {
        let Some(tab) = self.tab(id).filter(|tab| tab.is_document()) else {
            return Task::none();
        };
        if tab.mode == mode {
            return Task::none();
        }
        let reshapes = [tab.mode, mode].contains(&Mode::Source);
        if reshapes && self.is_shown(id) && tab.content.loaded().is_some() {
            self.reflow(Change::Mode(id, mode))
        } else {
            self.apply_mode(id, mode, None)
        }
    }

    pub(super) fn apply_mode(
        &mut self,
        id: TabId,
        mode: Mode,
        layout: Option<&PageLayout>,
    ) -> Task<Message> {
        let active = self.active == Some(id);
        let wrap = self.editor_message(id);
        let Some(tab) = self
            .tab_mut(id)
            .filter(|tab| tab.is_document() && tab.mode != mode)
        else {
            return Task::none();
        };
        let from = std::mem::replace(&mut tab.mode, mode);
        let title = tab.title();
        let place = reading_offset(tab);
        if mode == Mode::Source {
            tab.find.hide();
        }
        let entered = match tab.content.loaded_mut() {
            Some(loaded) => switch(loaded, from, mode, place, layout).map(wrap),
            None => Task::none(),
        };
        self.status = Some(Phrase::pending(match (active, mode) {
            (true, Mode::Locked) => lock::LOCKED.to_owned(),
            (true, Mode::Edit) if from == Mode::Locked => lock::UNLOCKED.to_owned(),
            (true, Mode::Edit) => EDITING.to_owned(),
            (true, Mode::Source) => SOURCE.to_owned(),
            (false, Mode::Locked) => format!("已鎖定分頁「{title}」的編輯"),
            (false, Mode::Edit) => format!("已解除分頁「{title}」的鎖定"),
            (false, Mode::Source) => format!("分頁「{title}」已切到原始文字"),
        }));
        if active && mode == Mode::Source {
            entered.chain(operation::focus(EDITOR_ID))
        } else {
            entered
        }
    }

    pub(super) fn sync_source(&mut self) {
        for id in self.shown_tabs() {
            let Some(tab) = self.tab_mut(id).filter(|tab| tab.mode == Mode::Source) else {
                continue;
            };
            let place = reading_offset(tab);
            let arrived = heading_of(tab).is_some();
            if let Some(loaded) = tab.content.loaded_mut()
                && !loaded.editor.is_whole()
            {
                loaded.editor.open_whole(&loaded.document, place, false);
                if arrived {
                    loaded.editor.arrive(&loaded.document, place);
                }
            }
        }
    }
}

impl Tab {
    pub(super) fn arrive_at_block(&mut self, block: usize) {
        if let Some(loaded) = self.content.loaded_mut()
            && let Some(block) = loaded.document.blocks().get(block)
        {
            let at = block.range().start;
            loaded.editor.arrive(&loaded.document, at);
        }
    }

    pub(super) fn arrive_at_place(&mut self) {
        let entry = self.history.current();
        if entry.position.is_none() && entry.anchor.is_some() && heading_of(self).is_none() {
            return;
        }
        let at = reading_offset(self);
        if let Some(loaded) = self.content.loaded_mut() {
            loaded.editor.arrive(&loaded.document, at);
        }
    }
}

fn heading_of(tab: &Tab) -> Option<usize> {
    let entry = tab.history.current();
    let anchor = entry.anchor.as_deref();
    let anchor = anchor.filter(|_| entry.position.is_none())?;
    find_anchor(&tab.content.loaded()?.document, anchor)
}

fn reading_offset(tab: &Tab) -> usize {
    let position = tab.history.current().position;
    let block = match position {
        Some(position) => Some(position.block).filter(|block| *block > 0),
        None => heading_of(tab),
    };
    tab.content
        .loaded()
        .zip(block)
        .and_then(|(loaded, block)| loaded.document.blocks().get(block))
        .map_or(0, |block| block.range().start)
}

fn switch(
    loaded: &mut Loaded,
    from: Mode,
    mode: Mode,
    place: usize,
    layout: Option<&PageLayout>,
) -> Task<editor::Message> {
    let editing = loaded.editor.cursor();
    let seen = editing.is_some_and(|cursor| {
        layout.is_some_and(|layout| {
            let blocks = loaded.document.blocks();
            let index = blocks.partition_point(|block| block.range().end < cursor);
            layout.shows(index.min(blocks.len().saturating_sub(1)))
        })
    });
    let entered = match (from, mode) {
        (_, Mode::Source) => {
            loaded.page.clear_marks();
            loaded.page.set_selection(None);
            let cursor = editing.unwrap_or(place);
            loaded.editor.open_whole(&loaded.document, cursor, false);
            Task::none()
        }
        (Mode::Source, _) => match loaded.editor.close_whole() {
            Some(cursor) if mode == Mode::Edit && loaded.prompt.is_none() => {
                loaded.editor.resume(&loaded.document, &loaded.page, cursor)
            }
            _ => Task::none(),
        },
        _ => {
            let close = editor::Message::Close;
            let (task, _) = loaded
                .editor
                .update(&mut loaded.document, &mut loaded.page, close);
            task
        }
    };
    let held = layout
        .and_then(super::zoom::anchor_of)
        .map_or_else(Task::none, |(block, fraction)| {
            loaded.page.scroll_within_block(block, fraction)
        });
    let shown = if seen {
        loaded.editor.reveal_caret(&loaded.page)
    } else {
        Task::none()
    };
    entered.chain(held).chain(shown)
}
