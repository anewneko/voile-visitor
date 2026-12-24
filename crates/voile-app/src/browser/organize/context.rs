use std::ops::Range;

use iced::{Element, Point, Task};
use voile_core::organize::enclosing_heading;

use super::place::editor_covers;
use super::{OrganizeMessage, Start, context_area, organizing};
use crate::browser::menu::{Entry, Placement, first};
use crate::browser::mode::Mode;
use crate::browser::{Browser, Message};
use crate::i18n::organize as words;
use crate::render::{PageLayout, link_under};
use crate::theme::Icon;

fn start(start: Start) -> Message {
    organizing(OrganizeMessage::Start(start))
}

pub(super) fn block_at(layout: &PageLayout, y: f32) -> Option<usize> {
    let wanted = layout.scroll_y + y;
    let last = layout.blocks.len().checked_sub(1)?;
    match layout.blocks.iter().rposition(|block| block.top <= wanted) {
        None => Some(0),
        Some(index) if index == last => {
            let block = layout.blocks[last];
            (wanted <= block.top + block.height).then_some(last)
        }
        found => found,
    }
}

pub(super) fn chosen_blocks(
    selection: Option<Range<usize>>,
    block: Option<usize>,
) -> Option<Range<usize>> {
    match (selection, block) {
        (Some(range), Some(block)) if range.contains(&block) => Some(range),
        (_, Some(block)) => Some(block..block + 1),
        (selection, None) => selection,
    }
}

impl Browser {
    pub(super) fn open_context(&mut self, at: Point, y: f32, by_key: bool) -> Task<Message> {
        self.menu = false;
        let Some(loaded) = self.active_tab().and_then(|tab| tab.content.loaded()) else {
            return Task::none();
        };
        let editing = loaded.editor.is_editing();
        let anywhere = by_key || loaded.editor.is_whole();
        let layout = if editing && loaded.page.len() == 0 {
            Task::done(None)
        } else {
            loaded.page.measure().map(Some)
        };
        layout.then(move |layout| {
            let on_editor = if editing && !anywhere {
                editor_covers(at)
            } else {
                Task::done(editing)
            };
            on_editor.then(move |on_editor| {
                let layout = layout.clone();
                let link = if by_key || on_editor {
                    Task::done(None)
                } else {
                    link_under(at)
                };
                link.map(move |link| {
                    organizing(OrganizeMessage::Measured {
                        at,
                        y,
                        by_key,
                        on_editor,
                        link,
                        layout: layout.clone(),
                    })
                })
            })
        })
    }

    pub(super) fn context_measured(
        &mut self,
        at: Point,
        y: f32,
        by_key: bool,
        layout: Option<&PageLayout>,
    ) {
        let selected = self
            .selection_range()
            .filter(|_| by_key)
            .map(|range| range.end - 1);
        let block = selected.or_else(|| layout.and_then(|layout| block_at(layout, y)));
        self.organizer.context = Some((at, block));
        self.prepare_text_actions();
        self.highlight = if by_key {
            first(&self.context_entries(block))
        } else {
            None
        };
    }

    pub(in crate::browser) fn with_context_menu<'a>(
        &'a self,
        page: Element<'a, Message>,
        focused: bool,
    ) -> Element<'a, Message> {
        let area = context_area(page, focused, |at, y| {
            organizing(OrganizeMessage::Context {
                at,
                y,
                by_key: false,
            })
        });
        let (at, entries) = match self.organizer.context.filter(|_| focused) {
            Some((at, block)) => (at, Some(self.context_entries(block))),
            None => (Point::ORIGIN, None),
        };
        self.with_menu(
            area,
            entries,
            Placement::At(at),
            organizing(OrganizeMessage::CloseContext),
        )
    }

    pub(in crate::browser) fn context_entries(&self, block: Option<usize>) -> Vec<Entry<Message>> {
        if self
            .active_tab()
            .is_some_and(|tab| tab.mode == Mode::Source)
        {
            return self.editor_entries();
        }
        let able = self.can_organize();
        let loaded = self.active_tab().and_then(|tab| tab.content.loaded());
        let selection = self.selection_range();
        let selected = selection
            .as_ref()
            .is_some_and(|range| block.is_none_or(|block| range.contains(&block)));
        let in_section = loaded
            .zip(block)
            .is_some_and(|(loaded, block)| enclosing_heading(&loaded.document, block).is_some());
        let label = if selected {
            words::Menu::MoveSelection
        } else {
            words::Menu::MoveBlock
        };
        let movable = able && chosen_blocks(selection, block).is_some();
        let mut entries = self.repair_entries();
        let texts = if self.organizer.on_editor {
            self.editor_entries()
        } else {
            self.text_entries()
        };
        if !entries.is_empty() && !texts.is_empty() {
            entries.push(Entry::Separator);
        }
        entries.extend(texts);
        if !entries.is_empty() {
            entries.push(Entry::Separator);
        }
        entries.extend([
            Entry::item(
                label,
                None,
                movable.then(|| {
                    start(Start::Move {
                        block,
                        section: false,
                    })
                }),
            ),
            Entry::item(
                words::Menu::MoveSection,
                None,
                (able && in_section).then(|| {
                    start(Start::Move {
                        block,
                        section: true,
                    })
                }),
            ),
            Entry::Separator,
            Entry::item(words::Menu::Split, None, able.then(|| start(Start::Split))),
            Entry::item(words::Menu::Merge, None, able.then(|| start(Start::Merge))),
        ]);
        entries
    }

    pub(in crate::browser) fn organize_entries(
        &self,
        pick: impl Fn(Message) -> Message,
    ) -> Vec<Entry<Message>> {
        let able = self.can_organize();
        let selected = self
            .active_tab()
            .and_then(|tab| tab.content.loaded())
            .is_some_and(|loaded| loaded.page.has_selection());
        vec![
            Entry::item(
                words::Menu::MoveSelection,
                Some("Ctrl+Shift+M"),
                (able && selected).then(|| {
                    pick(start(Start::Move {
                        block: None,
                        section: false,
                    }))
                }),
            )
            .with_icon(Icon::MoveSection),
            Entry::item(
                words::Menu::Split,
                None,
                able.then(|| pick(start(Start::Split))),
            )
            .with_icon(Icon::Split),
            Entry::item(
                words::Menu::Merge,
                None,
                able.then(|| pick(start(Start::Merge))),
            )
            .with_icon(Icon::Merge),
        ]
    }
}
