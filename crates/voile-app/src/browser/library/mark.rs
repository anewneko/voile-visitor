use iced::widget::{container, tooltip};
use iced::{Color, Element, Theme};
use voile_core::library::{Access, LibraryEntry};

use crate::browser::view::hint;
use crate::browser::{Browser, Message};
use crate::theme::{self, Icon, Scheme, Shape, glyph};

const INSET: f32 = 2.0;
pub(crate) const EDITABLE_MARK: &str = "ai-mark-editable";
pub(crate) const READ_ONLY_MARK: &str = "ai-mark-read-only";

pub(crate) const fn mark_hint(access: Access) -> Option<&'static str> {
    match access {
        Access::Hidden => None,
        Access::ReadOnly => Some("AI 可以經 MCP 讀取這個書庫，不能修改"),
        Access::Editable => Some("AI 可以經 MCP 讀取和修改這個書庫"),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Paint {
    ink: Color,
    plate: Option<Color>,
}

fn paint(access: Access, scheme: &Scheme) -> Paint {
    if access == Access::Editable {
        Paint {
            ink: scheme.window,
            plate: Some(scheme.focus),
        }
    } else {
        Paint {
            ink: scheme.muted,
            plate: None,
        }
    }
}

impl Browser {
    pub(in crate::browser) fn access_mark(
        &self,
        entry: &LibraryEntry,
    ) -> Option<Element<'_, Message>> {
        let access = self.libraries.access(entry);
        let tip = mark_hint(access)?;
        let id = if access == Access::Editable {
            EDITABLE_MARK
        } else {
            READ_ONLY_MARK
        };
        let icon = glyph(Icon::Ai).tint(move |theme| paint(access, theme::scheme(theme)).ink);
        let plate = container(icon)
            .id(id)
            .padding(INSET)
            .style(move |theme: &Theme| {
                let style = container::Style::default().border(iced::Border {
                    radius: Shape::Tree.radius(),
                    ..iced::Border::default()
                });
                match paint(access, theme::scheme(theme)).plate {
                    Some(plate) => style.background(plate),
                    None => style,
                }
            });
        Some(tooltip(plate, hint(tip), tooltip::Position::Bottom).into())
    }
}

#[cfg(test)]
mod tests {
    use voile_core::library::Access;

    use super::{mark_hint, paint};
    use crate::theme::tests::assert_contrast;
    use crate::theme::{DARK, LIGHT};

    #[test]
    fn each_access_has_its_own_hint_and_hidden_has_no_mark() {
        assert_eq!(
            Access::ALL.map(mark_hint),
            [
                None,
                Some("AI 可以經 MCP 讀取這個書庫，不能修改"),
                Some("AI 可以經 MCP 讀取和修改這個書庫"),
            ]
        );
    }

    #[test]
    fn the_editable_mark_is_a_filled_plate_and_the_read_only_mark_a_bare_icon() {
        for scheme in [&DARK, &LIGHT] {
            let editable = paint(Access::Editable, scheme);
            let read_only = paint(Access::ReadOnly, scheme);
            assert_eq!(editable.plate, Some(scheme.focus));
            assert_eq!(read_only.plate, None);
            assert_eq!(read_only.ink, scheme.muted);
            assert_contrast(editable.ink, scheme.focus, 4.5, "可編輯圖示／強調色底");
            for background in [scheme.window, scheme.reading] {
                assert_contrast(scheme.focus, background, 3.0, "強調色底／背景");
                assert_contrast(read_only.ink, background, 3.0, "唯讀圖示／背景");
            }
        }
    }
}
