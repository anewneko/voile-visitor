use iced::widget::{container, text, tooltip};
use iced::{Element, Pixels};
use voile_core::library::{Access, LibraryEntry};

use crate::browser::view::hint;
use crate::browser::{Browser, Message};
use crate::i18n::library::AccessMark;
use crate::render::ui_bold_font;
use crate::theme;

const SIZE: f32 = 10.0;
const LINE: f32 = 14.0;
const PADDING: [f32; 2] = [1.0, 4.0];
#[cfg(test)]
pub(crate) const HEIGHT: f32 = LINE + 2.0 * PADDING[0];
pub(crate) const ACCESS_MARK: &str = "ai-mark";

pub(crate) const fn mark_hint(access: Access) -> Option<AccessMark> {
    match access {
        Access::Hidden => None,
        Access::ReadOnly => Some(AccessMark::ReadOnlyTip),
        Access::Editable => Some(AccessMark::EditableTip),
    }
}

impl Browser {
    pub(in crate::browser) fn access_mark(
        &self,
        entry: &LibraryEntry,
    ) -> Option<Element<'_, Message>> {
        let tip = mark_hint(self.libraries.access(entry))?;
        let label = text(AccessMark::Label)
            .size(SIZE)
            .line_height(Pixels(LINE))
            .font(ui_bold_font());
        let frame = container(label)
            .id(ACCESS_MARK)
            .padding(PADDING)
            .style(theme::style::mark);
        Some(tooltip(frame, hint(tip), tooltip::Position::Bottom).into())
    }
}

#[cfg(test)]
mod tests {
    use voile_core::library::Access;

    use super::mark_hint;

    #[test]
    fn each_access_has_its_own_hint_and_hidden_has_no_mark() {
        assert_eq!(
            Access::ALL.map(|access| mark_hint(access).map(|hint| hint.to_string())),
            [
                None,
                Some("AI 可以經 MCP 讀取這個書庫，不能修改".to_owned()),
                Some("AI 可以經 MCP 讀取和修改這個書庫".to_owned()),
            ]
        );
    }
}
