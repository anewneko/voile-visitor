use iced::widget::{Column, Row, column, container, row, text};
use iced::{Element, FillPortion};

use crate::browser::Message;
use crate::browser::view::faded_text;
use crate::render::ui_bold_font;
use crate::theme;

pub(super) struct Group {
    pub(super) title: &'static str,
    pub(super) shortcuts: &'static [Shortcut],
}

pub(super) struct Shortcut {
    pub(super) action: &'static str,
    pub(super) keys: &'static [&'static [&'static str]],
}

const fn group(title: &'static str, shortcuts: &'static [Shortcut]) -> Group {
    Group { title, shortcuts }
}

const fn key(action: &'static str, keys: &'static [&'static [&'static str]]) -> Shortcut {
    Shortcut { action, keys }
}

pub(super) const KEYS: &[Group] = &[
    group(
        "檔案與分頁",
        &[
            key("開啟檔案", &[&["Ctrl+O"]]),
            key("新增檔案", &[&["Ctrl+N"]]),
            key("儲存", &[&["Ctrl+S"]]),
            key("新分頁", &[&["Ctrl+T"]]),
            key("關閉分頁", &[&["Ctrl+W"]]),
            key(
                "切換到下一個／上一個分頁",
                &[&["Ctrl+Tab"], &["Ctrl+Shift+Tab"]],
            ),
            key("開始／結束左右對照", &[&["Ctrl+\\"]]),
            key("對照時換邊", &[&["F6"]]),
            key("在背景分頁開連結", &[&["Ctrl＋點連結"]]),
        ],
    ),
    group(
        "瀏覽與搜尋",
        &[
            key(
                "上一頁／下一頁",
                &[&["Alt+←", "瀏覽器上一頁鍵"], &["Alt+→", "瀏覽器下一頁鍵"]],
            ),
            key("重新載入", &[&["F5", "Ctrl+R"]]),
            key("網址列", &[&["Ctrl+L"]]),
            key("補完路徑或章節", &[&["Tab", "Shift+Tab"]]),
            key("頁內搜尋", &[&["Ctrl+F"]]),
            key(
                "下一處／上一處",
                &[&["Enter", "F3"], &["Shift+Enter", "Shift+F3"]],
            ),
            key("全選整頁", &[&["Ctrl+A"]]),
            key("複製選取的文字", &[&["Ctrl+C"]]),
            key("加入／移除書籤", &[&["Ctrl+D"]]),
            key("書籤", &[&["Ctrl+Shift+O"]]),
            key("閱讀紀錄", &[&["Ctrl+H"]]),
            key(
                "字級放大／縮小／回到 100%",
                &[&["Ctrl+＝", "Ctrl+＋"], &["Ctrl+－"], &["Ctrl+0"]],
            ),
            key("用滾輪縮放字級", &[&["Ctrl＋滾輪"]]),
        ],
    ),
    group(
        "編輯",
        &[
            key("編輯與鎖定切換", &[&["Ctrl+E"]]),
            key("離開編輯", &[&["Esc"]]),
            key("復原／重做", &[&["Ctrl+Z"], &["Ctrl+Y", "Ctrl+Shift+Z"]]),
            key("防窺／取消防窺", &[&["Ctrl+Shift+P"]]),
            key("搬移選取的段落", &[&["Ctrl+Shift+M"]]),
        ],
    ),
    group(
        "編輯框內",
        &[
            key("粗體／斜體", &[&["Ctrl+B"], &["Ctrl+I"]]),
            key("縮排／取消縮排", &[&["Tab"], &["Shift+Tab"]]),
            key("以字為單位移動", &[&["Ctrl+←", "Ctrl+→"]]),
            key("刪除前／後一個字", &[&["Ctrl+Backspace"], &["Ctrl+Delete"]]),
            key(
                "到開頭／結尾",
                &[&["Home", "Ctrl+Home"], &["End", "Ctrl+End"]],
            ),
            key("全選", &[&["Ctrl+A"]]),
            key("剪下／複製／貼上", &[&["Ctrl+X"], &["Ctrl+C"], &["Ctrl+V"]]),
        ],
    ),
    group(
        "書庫與檔案樹",
        &[
            key("書庫", &[&["Ctrl+Shift+L"]]),
            key("顯示／隱藏檔案樹", &[&["Ctrl+B"]]),
            key("改名／移動文件", &[&["F2"]]),
            key("重新命名檔案樹的項目", &[&["F2"]]),
            key("刪除檔案樹的項目", &[&["Delete"]]),
        ],
    ),
    group(
        "選單與介面",
        &[
            key("「⋯」選單", &[&["F10"]]),
            key("右鍵選單", &[&["選單鍵", "Shift+F10"]]),
            key(
                "在選單裡選擇",
                &[&["↑", "↓", "Home", "End", "Enter", "空白鍵"]],
            ),
            key("關閉彈窗或選單", &[&["Esc"]]),
            key("設定", &[&["Ctrl+,"]]),
            key("關於", &[&["F1"]]),
        ],
    ),
];

const NAME_PORTION: u16 = 2;
const KEYS_PORTION: u16 = 3;

fn keycap(label: &'static str) -> Element<'static, Message> {
    container(text(label).size(12))
        .padding([2, 7])
        .style(theme::style::keycap)
        .into()
}

fn line(shortcut: &Shortcut) -> Element<'static, Message> {
    let mut caps = Vec::new();
    for (index, alternatives) in shortcut.keys.iter().enumerate() {
        if index > 0 {
            caps.push(
                container(text("／").size(12).style(faded_text))
                    .padding([2, 0])
                    .into(),
            );
        }
        caps.extend(alternatives.iter().map(|label| keycap(label)));
    }
    row![
        container(text(shortcut.action).size(13))
            .padding([3, 0])
            .width(FillPortion(NAME_PORTION)),
        Row::with_children(caps)
            .spacing(6)
            .width(FillPortion(KEYS_PORTION))
            .wrap()
            .vertical_spacing(6),
    ]
    .spacing(16)
    .into()
}

fn section(group: &Group) -> Element<'static, Message> {
    column![
        text(group.title).size(14).font(ui_bold_font()),
        Column::with_children(group.shortcuts.iter().map(line)).spacing(6),
    ]
    .spacing(10)
    .into()
}

pub(super) fn keys() -> Element<'static, Message> {
    column![
        text("只列出按鍵，不能修改。").size(13).style(faded_text),
        Column::with_children(KEYS.iter().map(section)).spacing(22),
    ]
    .spacing(16)
    .into()
}
