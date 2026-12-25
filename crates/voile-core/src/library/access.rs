use std::fmt;

use serde::{Deserialize, Serialize};

use super::{LibraryEntry, LibraryError, LibraryId, Registry};
use crate::language::localized;

/// AI 經 MCP 能對一個書庫做什麼。由低到高排序，兩個權限取較嚴格的一邊就是取較小的。
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "kebab-case")]
pub enum Access {
    /// 對 AI 而言這個書庫不存在。
    Hidden,
    /// 可以搜尋、列出、讀取，不能修改。
    ReadOnly,
    /// 可以讀取與修改（預設）。
    #[default]
    Editable,
}

impl Access {
    /// 所有權限，由嚴格到寬鬆。
    pub const ALL: [Self; 3] = [Self::Hidden, Self::ReadOnly, Self::Editable];

    /// 是否可以修改書庫中的文件。
    pub fn allows_writing(self) -> bool {
        self == Self::Editable
    }
}

impl fmt::Display for Access {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Hidden => "隱藏",
            Self::ReadOnly => "唯讀",
            Self::Editable => "可編輯",
        })
    }
}

localized! {
    Access {
        Hidden => { en: "Hidden", ja: "非表示" },
        ReadOnly => { en: "Read-only", ja: "読み" },
        Editable => { en: "Editable", ja: "編集可能" },
    }
}

impl Registry {
    /// AI 經 MCP 能對這個書庫做什麼；沒有設定過就是可編輯。
    ///
    /// 清單由使用者手寫時，根目錄可能互相包含，這時取其中最嚴格的，才不會從外層讀到內層。
    pub fn access(&self, entry: &LibraryEntry) -> Access {
        self.entries
            .iter()
            .filter(|other| other.contains(entry.root()) || entry.contains(other.root()))
            .map(|other| self.stored_access(other.id()))
            .min()
            .unwrap_or_default()
    }

    /// 只留下 AI 看得到的書庫，給 MCP 查詢用；隱藏的書庫在結果中和不存在一樣。
    #[must_use]
    pub fn visible(&self) -> Self {
        let mut visible = self.clone();
        visible
            .entries
            .retain(|entry| self.access(entry) != Access::Hidden);
        visible
    }

    /// 設定 AI 經 MCP 能對書庫做什麼並寫回清單檔，回傳那個書庫；不在清單中時為 `None`。
    /// 先重新讀取清單，避免蓋掉其他程式的修改；寫入失敗時維持原本的權限。
    pub fn set_access(
        &mut self,
        id: &LibraryId,
        access: Access,
    ) -> Result<Option<LibraryEntry>, LibraryError> {
        self.reload()?;
        let Some(entry) = self.get(id).cloned() else {
            return Ok(None);
        };
        let previous = self.stored_access(id);
        if previous != access {
            self.limit(id, access);
            if let Err(error) = self.save() {
                self.limit(id, previous);
                return Err(error);
            }
        }
        Ok(Some(entry))
    }

    pub(super) fn stored_access(&self, id: &LibraryId) -> Access {
        self.limits.get(id).copied().unwrap_or_default()
    }

    pub(super) fn limit(&mut self, id: &LibraryId, access: Access) {
        if access == Access::default() {
            self.limits.remove(id);
        } else {
            self.limits.insert(id.clone(), access);
        }
    }
}
