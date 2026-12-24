use iced::Task;
use iced::widget::operation;

use super::{FindBar, FindMessage, input_id, prefill};
use crate::browser::mode::Mode;
use crate::browser::tab::Loaded;
use crate::browser::{Browser, Message};
use crate::editor;
use crate::i18n::Phrase;
use crate::render::{MarkTarget, Page};

const NOT_IN_SOURCE: &str = "原始文字不能頁內搜尋，請先切回「編輯」或「鎖定」";

impl Browser {
    pub(in crate::browser) fn find(&mut self, message: FindMessage) -> Task<Message> {
        match message {
            FindMessage::Open => self.open_find(),
            FindMessage::Origin(block) => self.find_from(block),
            FindMessage::Changed(query) => self.change_query(query),
            FindMessage::Submitted => self.step_find(!self.modifiers.shift()),
            FindMessage::Step { forward } => self.step_find(forward),
            FindMessage::Close => {
                self.close_find();
                Task::none()
            }
        }
    }

    pub(in crate::browser) fn close_find(&mut self) -> bool {
        let Some((find, loaded)) = self.active_find() else {
            return false;
        };
        find.hide();
        loaded.page.clear_marks();
        true
    }

    pub(in crate::browser) fn sync_find(&mut self) {
        for tab in &mut self.tabs {
            let find = &mut tab.find;
            let Some(loaded) = tab.content.loaded_mut().filter(|_| find.open) else {
                continue;
            };
            let terms = find.terms();
            let expected = (!terms.is_empty()).then_some(terms.as_slice());
            if find.revision == Some(loaded.page.revision())
                && loaded.page.marked_terms() == expected
            {
                continue;
            }
            let near = find.current_target();
            let hits = remark(find, &mut loaded.page);
            find.keep_near(hits, near);
            loaded.page.set_current_mark(find.current_target());
        }
    }

    fn open_find(&mut self) -> Task<Message> {
        let Some(editing) = self
            .active_tab()
            .and_then(|tab| tab.content.loaded())
            .map(|loaded| loaded.editor.is_editing())
        else {
            return Task::none();
        };
        if self
            .active_tab()
            .is_some_and(|tab| tab.mode == Mode::Source)
        {
            self.status = Some(Phrase::pending(NOT_IN_SOURCE));
            return Task::none();
        }
        let leave = if editing {
            self.edit(editor::Message::Close)
        } else {
            Task::none()
        };
        let Some(tab) = self.active_tab_mut() else {
            return leave;
        };
        let Some(loaded) = tab.content.loaded_mut() else {
            return leave;
        };
        let find = &mut tab.find;
        let selected = loaded.page.selected_text().as_deref().and_then(prefill);
        let fresh = !find.open || selected.as_ref().is_some_and(|text| *text != find.query);
        find.open = true;
        if let Some(text) = selected {
            find.query = text;
        }
        let focus = operation::focus(input_id()).chain(operation::select_all(input_id()));
        if !fresh {
            return Task::batch([leave, focus]);
        }
        find.hits = remark(find, &mut loaded.page);
        find.restart(find.origin);
        loaded.page.set_current_mark(find.current_target());
        let origin = loaded.page.measure().map(|layout| {
            Message::Find(FindMessage::Origin(
                layout.top_block().map(|(block, _)| block),
            ))
        });
        Task::batch([leave, focus, origin])
    }

    fn find_from(&mut self, block: Option<usize>) -> Task<Message> {
        let Some((find, loaded)) = self.active_find() else {
            return Task::none();
        };
        find.origin = block.unwrap_or(0);
        find.restart(find.origin);
        loaded.page.set_current_mark(find.current_target());
        reveal(find, &loaded.page)
    }

    fn change_query(&mut self, query: String) -> Task<Message> {
        let Some((find, loaded)) = self.active_find() else {
            return Task::none();
        };
        find.query = query;
        let start = find
            .current_target()
            .map_or(find.origin, |target| target.block);
        find.hits = remark(find, &mut loaded.page);
        find.restart(start);
        loaded.page.set_current_mark(find.current_target());
        reveal(find, &loaded.page)
    }

    fn step_find(&mut self, forward: bool) -> Task<Message> {
        if !self.active_tab().is_some_and(|tab| tab.find.open) {
            return self.open_find();
        }
        let Some((find, loaded)) = self.active_find() else {
            return Task::none();
        };
        if !find.step(forward) {
            return Task::none();
        }
        loaded.page.set_current_mark(find.current_target());
        reveal(find, &loaded.page)
    }

    fn active_find(&mut self) -> Option<(&mut FindBar, &mut Loaded)> {
        let tab = self.active_tab_mut()?;
        let loaded = tab.content.loaded_mut()?;
        tab.find.open.then_some((&mut tab.find, loaded))
    }
}

fn remark(find: &mut FindBar, page: &mut Page) -> Vec<MarkTarget> {
    page.set_marks(&find.terms(), None);
    find.revision = Some(page.revision());
    page.mark_targets()
}

#[expect(
    clippy::cast_precision_loss,
    reason = "區塊內的命中數遠小於 f32 能精確表示的範圍"
)]
fn reveal(find: &FindBar, page: &Page) -> Task<Message> {
    let Some((block, nth, count)) = find.span() else {
        return Task::none();
    };
    let count = count.max(1) as f32;
    page.reveal_block(block, nth as f32 / count, (nth + 1) as f32 / count)
}
