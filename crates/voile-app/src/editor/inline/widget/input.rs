use std::time::Instant;

use iced::advanced::input_method::{InputMethod, Purpose};
use iced::advanced::text::Paragraph as _;
use iced::advanced::{Clipboard, Layout, Shell, clipboard, input_method};
use iced::{Event, Point, Vector, keyboard, mouse, window};

use super::{Click, Drag, InlineEditor, State};
use crate::editor::inline::caret;
use crate::editor::inline::display::Bias;
use crate::editor::inline::keys::{self, Key};
use crate::editor::inline::state::Action;
use crate::render::{
    DRAG_DISTANCE, double_click_interval, edge_distance, edge_inside, edge_speed, hit,
};

impl<M> InlineEditor<'_, M> {
    pub(super) fn handle(
        &self,
        state: &mut State,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
    ) {
        match event {
            Event::Window(window::Event::RedrawRequested(now)) => {
                self.redraw(state, *now, layout, shell);
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                self.press(state, layout, cursor, shell);
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let Some(drag) = &mut state.drag else {
                    return;
                };
                let Some(at) = cursor.land().position() else {
                    return;
                };
                drag.at = at;
                let target = edge_inside(state.viewport, at);
                self.place(state, layout, target, true, shell);
                if edge_speed(state.viewport, at) != 0.0 {
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                state.drag = None;
            }
            Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                state.modifiers = *modifiers;
            }
            Event::Keyboard(event) if state.focused => {
                state.activity = Some(Instant::now());
                if let Some(action) =
                    keys::key(event).and_then(|key| self.keyed(state, key, clipboard))
                {
                    self.publish(shell, action);
                }
                shell.capture_event();
            }
            Event::InputMethod(event) if state.focused => {
                state.activity = Some(Instant::now());
                let action = match event {
                    input_method::Event::Preedit(text, caret) => {
                        Action::Preedit(text.clone(), caret.clone())
                    }
                    input_method::Event::Commit(text) => Action::Commit(text.clone()),
                    input_method::Event::Closed => Action::Preedit(String::new(), None),
                    input_method::Event::Opened => return,
                };
                self.publish(shell, action);
                shell.capture_event();
            }
            _ => {}
        }
    }

    fn redraw(
        &self,
        state: &mut State,
        now: Instant,
        layout: Layout<'_>,
        shell: &mut Shell<'_, M>,
    ) {
        state.now = Some(now);
        if let Some(at) = self.pending.filter(|&at| state.placed != Some(at)) {
            state.placed = Some(at);
            state.focused = true;
            state.activity = Some(now);
            let target = Point::new(layout.position().x + at.x, layout.position().y + at.y);
            self.place(state, layout, target, false, shell);
        }
        if let Some(drag) = &mut state.drag {
            let speed = edge_speed(state.viewport, drag.at);
            if speed == 0.0 {
                drag.tick = None;
            } else {
                let elapsed = drag.tick.map(|tick| now.saturating_duration_since(tick));
                drag.tick = Some(now);
                let dy = elapsed.map_or(0.0, |elapsed| edge_distance(speed, elapsed));
                drag.at.y += dy;
                let target = edge_inside(state.viewport, drag.at) + Vector::new(0.0, dy);
                if dy != 0.0 {
                    self.publish(shell, Action::Scroll(dy));
                }
                self.place(state, layout, target, true, shell);
                shell.request_redraw();
            }
        }
        if state.focused {
            let caret = self.caret(state) + (layout.position() - Point::ORIGIN);
            shell.request_input_method(&InputMethod::<&str>::Enabled {
                cursor: caret,
                purpose: Purpose::Normal,
                preedit: None,
            });
            shell.request_redraw_at(state.next_blink(now));
        }
    }

    fn press(
        &self,
        state: &mut State,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        shell: &mut Shell<'_, M>,
    ) {
        let Some(at) = cursor.position_over(layout.bounds()) else {
            state.focused = false;
            state.drag = None;
            return;
        };
        let now = Instant::now();
        state.focused = true;
        state.activity = Some(now);
        let count = match state.click {
            Some(click)
                if now.saturating_duration_since(click.at) <= double_click_interval()
                    && click.point.distance(at) <= DRAG_DISTANCE =>
            {
                click.count % 3 + 1
            }
            _ => 1,
        };
        let bias = match (count, state.click) {
            (1, _) | (_, None) => hit_at(state, layout, at).1,
            (_, Some(first)) => first.bias,
        };
        state.click = Some(Click {
            at: now,
            point: at,
            count,
            bias,
        });
        state.drag = None;
        match count {
            1 => {
                self.place(state, layout, at, state.modifiers.shift(), shell);
                state.drag = Some(Drag { at, tick: None });
            }
            2 => self.publish(shell, Action::SelectWord { bias }),
            _ => self.publish(shell, Action::SelectAll),
        }
        shell.capture_event();
    }

    fn place(
        &self,
        state: &State,
        layout: Layout<'_>,
        at: Point,
        select: bool,
        shell: &mut Shell<'_, M>,
    ) {
        let (display, bias) = hit_at(state, layout, at);
        self.publish(
            shell,
            Action::Place {
                display,
                bias,
                select,
            },
        );
    }

    fn keyed(&self, state: &State, key: Key, clipboard: &mut dyn Clipboard) -> Option<Action> {
        let buffer = state.paragraph.buffer();
        let at = self.inline.caret();
        let place = |display: usize, bias: Bias, select: bool| Action::Place {
            display,
            bias,
            select,
        };
        Some(match key {
            Key::Action(action) => action,
            Key::Vertical { down, select } => {
                let caret = self.caret(state);
                let y = if down {
                    caret.y + caret.height * 1.5
                } else {
                    caret.y - caret.height * 0.5
                };
                let size = state.paragraph.min_bounds();
                let target = (y >= 0.0 && y <= size.height)
                    .then(|| caret::bias(hit(buffer, size, Point::new(caret.x, y))));
                Action::Vertical {
                    down,
                    select,
                    target,
                }
            }
            Key::Home { select } => place(caret::line_edges(buffer, at).0, Bias::Before, select),
            Key::End { select } => place(caret::line_edges(buffer, at).1, Bias::After, select),
            Key::Copy { cut } => {
                let text = self.inline.selected_source()?.to_owned();
                clipboard.write(clipboard::Kind::Standard, text);
                if !cut {
                    return None;
                }
                Action::Backspace
            }
            Key::Paste => Action::Paste(clipboard.read(clipboard::Kind::Standard)?),
        })
    }
}

fn hit_at(state: &State, layout: Layout<'_>, at: Point) -> (usize, Bias) {
    let bounds = layout.bounds();
    let relative = Point::new(at.x - bounds.x, at.y - bounds.y);
    caret::bias(hit(state.paragraph.buffer(), bounds.size(), relative))
}
