use iced::widget::{row, text, tooltip};
use iced::{Center, Element};
use voile_core::library::{Access, LibraryEntry, LibraryId};

use super::{Libraries, LibraryMessage};
use crate::browser::view::hint;
use crate::browser::{Browser, Message};
use crate::i18n::Phrase;
use crate::theme;

pub(super) const ACCESS_NOTE: &str = "「AI 權限」決定 AI 透過 MCP 能對書庫做什麼，改了立即生效，不影響你自己的操作。\
     它只管 MCP：AI 如果能直接開啟資料夾裡的檔案，仍然讀得到、改得了。";

fn tip(access: Access) -> &'static str {
    match access {
        Access::Hidden => "AI 透過 MCP 查不到這個書庫",
        Access::ReadOnly => "AI 可以搜尋和讀取，不能貼標籤、移動或歸檔",
        Access::Editable => "AI 可以讀取，也可以貼標籤、移動和歸檔",
    }
}

impl Libraries {
    pub(crate) fn access(&self, entry: &LibraryEntry) -> Access {
        self.registry
            .as_ref()
            .map_or_else(Access::default, |registry| registry.access(entry))
    }
}

impl Browser {
    pub(super) fn access_switch(&self, entry: &LibraryEntry) -> Element<'_, Message> {
        let access = self.libraries.access(entry);
        let chosen = Access::ALL
            .iter()
            .position(|option| *option == access)
            .unwrap_or_default();
        let options = [
            ("隱藏", Access::Hidden),
            ("唯讀", Access::ReadOnly),
            ("可編輯", Access::Editable),
        ]
        .map(|(label, access)| {
            let id = entry.id().clone();
            (
                label,
                Message::Library(LibraryMessage::SetAccess(id, access)),
            )
        });
        let switch = theme::segments(options, chosen, |index, part| {
            tooltip(
                part,
                hint(tip(Access::ALL[index])),
                tooltip::Position::Bottom,
            )
            .into()
        });
        row![text("AI 權限").size(13), switch]
            .spacing(8)
            .align_y(Center)
            .into()
    }

    pub(super) fn set_library_access(&mut self, id: &LibraryId, access: Access) {
        let libraries = &mut self.libraries;
        let Some(registry) = &mut libraries.registry else {
            return;
        };
        match registry.set_access(id, access) {
            Ok(Some(entry)) => {
                libraries.problem = None;
                self.status = Some(Phrase::pending(format!(
                    "書庫「{}」的 AI 權限是「{}」",
                    entry.name(),
                    registry.access(&entry)
                )));
            }
            Ok(None) => {
                self.status = Some(Phrase::pending("這個書庫已經不在清單中，沒有變更 AI 權限"));
            }
            Err(error) => {
                let message = format!("無法變更 AI 權限，維持原本的設定：{error}");
                libraries.problem = Some(message.clone());
                self.status = Some(Phrase::pending(message));
            }
        }
    }
}
