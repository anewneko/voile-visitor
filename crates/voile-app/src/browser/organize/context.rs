use iced::{Element, Point, Task};
use voile_core::organize::enclosing_heading;

use super::{OrganizeMessage, Start, context_area, organizing};
use crate::browser::menu::{Entry, Placement, panel, popup};
use crate::browser::{Browser, Message};
use crate::render::PageLayout;

fn start(start: Start) -> Message {
    organizing(OrganizeMessage::Start(start))
}

impl Browser {
    pub(super) fn open_context(&mut self, at: Point, y: f32) -> Task<Message> {
        self.menu = false;
        let Some(loaded) = self.active_tab().and_then(|tab| tab.content.loaded()) else {
            return Task::none();
        };
        loaded.page.measure().map(move |layout| {
            organizing(OrganizeMessage::Measured {
                at,
                y,
                layout: Some(layout),
            })
        })
    }

    pub(super) fn context_measured(&mut self, at: Point, y: f32, layout: Option<&PageLayout>) {
        let block = layout.and_then(|layout| {
            let wanted = layout.scroll_y + y;
            layout
                .blocks
                .iter()
                .rposition(|block| block.top <= wanted)
                .or_else(|| (!layout.blocks.is_empty()).then_some(0))
        });
        self.organizer.context = Some((at, block));
    }

    pub(in crate::browser) fn with_context_menu<'a>(
        &'a self,
        page: Element<'a, Message>,
    ) -> Element<'a, Message> {
        let area = context_area(page, |at, y| organizing(OrganizeMessage::Context { at, y }));
        let (at, panel) = match self.organizer.context {
            Some((at, block)) => (at, Some(panel(self.context_entries(block)))),
            None => (Point::ORIGIN, None),
        };
        popup(
            area,
            panel,
            Placement::At(at),
            organizing(OrganizeMessage::CloseContext),
        )
        .into()
    }

    fn context_entries(&self, block: Option<usize>) -> Vec<Entry<Message>> {
        let able = self.can_organize();
        let loaded = self.active_tab().and_then(|tab| tab.content.loaded());
        let selected = loaded.is_some_and(|loaded| loaded.page.has_selection());
        let in_section = loaded
            .zip(block)
            .is_some_and(|(loaded, block)| enclosing_heading(&loaded.document, block).is_some());
        let label = if selected {
            "搬移選取的段落…"
        } else {
            "搬移這個段落…"
        };
        let movable = able && (selected || block.is_some());
        vec![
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
                "搬移這一節…",
                None,
                (able && in_section).then(|| {
                    start(Start::Move {
                        block,
                        section: true,
                    })
                }),
            ),
            Entry::Separator,
            Entry::item("拆分這份文件…", None, able.then(|| start(Start::Split))),
            Entry::item(
                "把其他文件合併到這裡…",
                None,
                able.then(|| start(Start::Merge)),
            ),
        ]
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
                "搬移選取的段落…",
                Some("Ctrl+Shift+M"),
                (able && selected).then(|| {
                    pick(start(Start::Move {
                        block: None,
                        section: false,
                    }))
                }),
            ),
            Entry::item(
                "拆分這份文件…",
                None,
                able.then(|| pick(start(Start::Split))),
            ),
            Entry::item(
                "把其他文件合併到這裡…",
                None,
                able.then(|| pick(start(Start::Merge))),
            ),
        ]
    }
}
