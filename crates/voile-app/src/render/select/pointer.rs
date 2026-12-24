use std::time::Instant;

use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{Clipboard, Layout, Shell};
use iced::{Event, Point, Rectangle, Renderer, Vector, keyboard, mouse, window};

use super::Selection;
use super::click::double_click_interval;
use super::gesture::{DRAG_DISTANCE, Drag, Gesture, Pending};
use super::probe::{Pieces, Probe};
use super::scroll::{self, ScrollBy, Translation};
use super::surface::Surface;

pub(super) struct Context<'a, 'b, 'c, M> {
    pub tree: &'a mut Tree,
    pub layout: Layout<'b>,
    pub renderer: &'a Renderer,
    pub clipboard: &'a mut dyn Clipboard,
    pub shell: &'a mut Shell<'c, M>,
    pub viewport: &'a Rectangle,
}

pub(super) enum Flow {
    Forward,
    Capture,
}

impl<M> Surface<'_, M> {
    fn operate_content(&mut self, cx: &mut Context<'_, '_, '_, M>, operation: &mut dyn Operation) {
        self.content.as_widget_mut().operate(
            &mut cx.tree.children[0],
            cx.layout,
            cx.renderer,
            operation,
        );
    }

    fn probe(&mut self, cx: &mut Context<'_, '_, '_, M>) -> Pieces {
        let mut probe = Probe::default();
        self.operate_content(cx, &mut probe);
        probe.into_pieces()
    }

    fn translation(&mut self, cx: &mut Context<'_, '_, '_, M>) -> Vector {
        let mut translation = Translation::default();
        self.operate_content(cx, &mut translation);
        translation.0.unwrap_or(Vector::ZERO)
    }

    fn select(&self, cx: &mut Context<'_, '_, '_, M>, selection: Option<Selection>) {
        cx.shell.publish((self.on_select)(selection));
    }

    pub(super) fn forward(
        &mut self,
        cx: &mut Context<'_, '_, '_, M>,
        event: &Event,
        cursor: mouse::Cursor,
    ) {
        self.content.as_widget_mut().update(
            &mut cx.tree.children[0],
            event,
            cx.layout,
            cursor,
            cx.renderer,
            cx.clipboard,
            cx.shell,
            cx.viewport,
        );
    }

    fn replay(&mut self, cx: &mut Context<'_, '_, '_, M>, origin: Point) {
        let at = mouse::Cursor::Available(origin);
        for button in [
            mouse::Event::ButtonPressed(mouse::Button::Left),
            mouse::Event::ButtonReleased(mouse::Button::Left),
        ] {
            self.forward(cx, &Event::Mouse(button), at);
        }
    }

    fn press(&mut self, cx: &mut Context<'_, '_, '_, M>, g: &mut Gesture, at: Point) -> Flow {
        g.pending = None;
        let pieces = self.probe(cx);
        if pieces.on_button(at) {
            g.last_press = None;
            return Flow::Forward;
        }
        let Some(found) = pieces.find(at) else {
            g.last_press = None;
            if self.selection.is_some() {
                self.select(cx, None);
            }
            return Flow::Forward;
        };
        let spot = found.spot(at);
        let count = g.press(at, Instant::now(), double_click_interval());
        if count == 1 && g.shift {
            let anchor = self
                .selection
                .map(|selection| selection.anchor)
                .or(g.base)
                .unwrap_or(spot);
            g.drag = Drag::Dragging {
                anchor,
                focus: spot,
            };
            self.select(
                cx,
                Some(Selection {
                    anchor,
                    focus: spot,
                }),
            );
            return Flow::Capture;
        }
        let selection = match count {
            1 => {
                let link = found.link_at(at).is_some();
                if link {
                    g.last_press = None;
                }
                g.base = Some(spot);
                g.drag = Drag::Pressed {
                    origin: at,
                    anchor: spot,
                    link,
                };
                return Flow::Capture;
            }
            2 => found.word(at),
            _ => found.whole(),
        };
        g.drag = Drag::Held;
        self.select(cx, Some(selection));
        Flow::Capture
    }

    fn focus(&mut self, cx: &mut Context<'_, '_, '_, M>, g: &mut Gesture, at: Point) {
        let (anchor, previous) = match g.drag {
            Drag::Pressed { origin, anchor, .. } if origin.distance(at) > DRAG_DISTANCE => {
                (anchor, None)
            }
            Drag::Dragging { anchor, focus } => (anchor, Some(focus)),
            _ => return,
        };
        let inside = scroll::inside(cx.layout.bounds(), at);
        let focus = self.probe(cx).nearest(inside).unwrap_or(anchor);
        g.drag = Drag::Dragging { anchor, focus };
        if previous != Some(focus) {
            self.select(cx, Some(Selection { anchor, focus }));
        }
    }

    fn release(&mut self, cx: &mut Context<'_, '_, '_, M>, g: &mut Gesture) -> Flow {
        match g.release() {
            Drag::Pressed { origin, link, .. } => {
                if self.selection.is_some() {
                    self.select(cx, None);
                }
                let due = g.click_due(double_click_interval());
                match due {
                    Some(due) if !link && Instant::now() < due => {
                        let translation = self.translation(cx);
                        g.pending = Some(Pending {
                            origin,
                            translation,
                            due,
                        });
                        cx.shell.request_redraw_at(due);
                    }
                    _ => self.replay(cx, origin),
                }
                Flow::Capture
            }
            Drag::Dragging { .. } | Drag::Held => Flow::Capture,
            Drag::Idle => Flow::Forward,
        }
    }

    fn frame(&mut self, cx: &mut Context<'_, '_, '_, M>, g: &mut Gesture, now: Instant) {
        if let Some(pending) = g.pending {
            if now >= pending.due {
                g.pending = None;
                let moved = self.translation(cx) - pending.translation;
                self.replay(cx, pending.origin - moved);
            } else {
                cx.shell.request_redraw_at(pending.due);
            }
        }
        let (Drag::Dragging { .. }, Some(pointer)) = (g.drag, g.pointer) else {
            g.last_frame = None;
            return;
        };
        let speed = scroll::speed(cx.layout.bounds(), pointer);
        if speed == 0.0 {
            g.last_frame = None;
            return;
        }
        if let Some(last) = g.last_frame {
            let dy = scroll::distance(speed, now.saturating_duration_since(last));
            self.operate_content(cx, &mut ScrollBy::new(dy));
            self.focus(cx, g, pointer);
        }
        g.last_frame = Some(now);
        cx.shell.request_redraw();
    }

    pub(super) fn handle(
        &mut self,
        cx: &mut Context<'_, '_, '_, M>,
        g: &mut Gesture,
        event: &Event,
        cursor: mouse::Cursor,
    ) -> Flow {
        match event {
            Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                g.shift = modifiers.shift();
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(at) = cursor.position() {
                    return self.press(cx, g, at);
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some(at) = cursor.land().position() {
                    g.pointer = Some(at);
                    self.focus(cx, g, at);
                    if matches!(g.drag, Drag::Dragging { .. })
                        && scroll::speed(cx.layout.bounds(), at) != 0.0
                    {
                        cx.shell.request_redraw();
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                return self.release(cx, g);
            }
            Event::Window(window::Event::RedrawRequested(now)) => self.frame(cx, g, *now),
            _ => {}
        }
        Flow::Forward
    }
}
