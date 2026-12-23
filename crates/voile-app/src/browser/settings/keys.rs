use iced::widget::{Column, column, row, text};
use iced::{Element, Fill};

use crate::browser::Message;
use crate::browser::view::faded_text;

pub(super) const KEYS: &[(&str, &str)] = &[
    (
        "開啟檔案",
        "Ctrl+O、「⋯」選單或歡迎頁的「開啟檔案…」、把檔案拖進視窗",
    ),
    ("新分頁", "Ctrl+T、分頁列的「+」"),
    ("關閉目前分頁", "Ctrl+W；任一分頁：按 ×、在分頁上按中鍵"),
    (
        "切換分頁",
        "Ctrl+Tab（下一個）、Ctrl+Shift+Tab（上一個）；拖曳分頁可排序",
    ),
    (
        "左右對照",
        "Ctrl+\\（再按一次結束）、「⋯」選單；在分頁上按右鍵選「在右邊對照」；換邊 F6 或在另一邊按一下；在分隔線上連按兩下回到各半",
    ),
    (
        "分頁選單",
        "在分頁上按右鍵：關閉其他分頁、關閉已存檔的分頁、複製成 Markdown 連結等",
    ),
    ("在背景分頁開連結", "Ctrl＋點連結、中鍵點連結"),
    (
        "上一頁／下一頁",
        "Alt+←／Alt+→、滑鼠側鍵、鍵盤的瀏覽器上一頁／下一頁鍵、工具列 ←／→",
    ),
    ("重新載入", "F5、Ctrl+R、「⋯」選單"),
    (
        "網址列",
        "Ctrl+L（全選），輸入路徑後 Enter（資料夾會列出裡面的內容）；輸入其他文字按 Enter 搜尋書庫；Tab／Shift+Tab 補完路徑或「#」後的章節，清單開著時 ↑／↓ 選擇",
    ),
    ("存檔", "Ctrl+S、「⋯」選單"),
    (
        "復原／重做",
        "Ctrl+Z／Ctrl+Y 或 Ctrl+Shift+Z（不在編輯中也能用；網址列或標籤輸入框有焦點、分頁鎖定時不作用）",
    ),
    (
        "鎖定／解除鎖定目前分頁的編輯",
        "Ctrl+E、文件頁面右上角的「鎖定編輯」開關",
    ),
    ("加入／移除書籤", "Ctrl+D、工具列 ☆／★"),
    ("書籤", "Ctrl+Shift+O（再按一次關閉）、「⋯」選單"),
    ("閱讀紀錄", "Ctrl+H（再按一次關閉）、「⋯」選單"),
    (
        "書庫",
        "Ctrl+Shift+L（再按一次關閉）、「⋯」選單、歡迎頁的「管理書庫…」",
    ),
    ("回到上次的搜尋結果", "「⋯」選單的「搜尋結果」"),
    ("改名／移動文件", "F2、「⋯」選單（只限書庫內的文件）"),
    (
        "搬移段落、拆分、合併文件",
        "Ctrl+Shift+M（搬移選取的段落）、「⋯」選單、在頁面上按右鍵（只限書庫內的文件）",
    ),
    (
        "選取文字",
        "在渲染畫面拖曳；雙擊選字、三擊選整段；Shift＋點擊延伸",
    ),
    (
        "全選整頁",
        "Ctrl+A（不在編輯中、網址列與標籤輸入框沒有焦點時）",
    ),
    ("複製選取的文字", "選取後按 Ctrl+C"),
    (
        "防窺／取消防窺",
        "選取文字後按 Ctrl+Shift+P（渲染畫面或編輯框內；編輯框內沒有選取時對游標所在的字；分頁鎖定時不作用）；在渲染畫面選取後按右鍵也有防窺、粗體、斜體",
    ),
    (
        "進入編輯",
        "點區塊（放開滑鼠後等雙擊間隔；點連結會開啟連結）",
    ),
    (
        "頁內搜尋",
        "Ctrl+F；下一處 Enter、F3；上一處 Shift+Enter、Shift+F3（搜尋列沒開時 F3 等於 Ctrl+F）",
    ),
    (
        "Esc",
        "依序：關閉彈窗、「⋯」選單或右鍵選單 → 收起網址列的候選清單 → 離開編輯 → 關閉詢問卡片（等於「取消」）→ 關閉頁內搜尋列 → 取消選取 → 清除搜尋命中標示；每按一次處理一層",
    ),
    ("離開編輯", "Esc、點區塊外的空白處"),
    (
        "編輯框內",
        "方向鍵在區塊頭尾時跨到上／下一個區塊；Shift＋方向鍵選取（不跨區塊）；Ctrl+←／→ 以字為單位移動（連續的中文算一個字）；Ctrl+Backspace／Ctrl+Delete 刪除游標前／後的一個字；Tab／Shift+Tab 整行縮排／取消縮排；Home／End；Ctrl+Home／End 到區塊頭尾；Ctrl+A 全選（區塊內）；Ctrl+C／X／V；段落與標題裡 Ctrl+B／Ctrl+I 切換粗體／斜體；在區塊開頭 Backspace、結尾 Delete 合併；段落中 Enter 兩次再打字分成兩段",
    ),
    ("切換深色／淺色", "設定的「外觀」（沒有快捷鍵）"),
    (
        "字級放大／縮小／回到 100%",
        "Ctrl+＝（Ctrl+＋、數字鍵盤＋）／Ctrl+－／Ctrl+0；閱讀區 Ctrl＋滾輪；點狀態列的倍率回到 100%；設定的「外觀」",
    ),
    (
        "隱藏／顯示檔案樹",
        "Ctrl+B（段落或標題的編輯框有焦點時是粗體）、工具列「檔案樹」",
    ),
    ("設定", "Ctrl+,、「⋯」選單"),
    ("關於", "F1、「⋯」選單、歡迎頁「關於 Voile Visitor」"),
];

const NAME_WIDTH: f32 = 200.0;

pub(super) fn keys() -> Element<'static, Message> {
    let rows = KEYS.iter().map(|(action, keys)| {
        row![
            text(*action).size(13).width(NAME_WIDTH),
            text(*keys).size(13).width(Fill),
        ]
        .spacing(16)
        .into()
    });
    column![
        text("只列出按鍵，不能修改。").size(13).style(faded_text),
        Column::with_children(rows).spacing(10),
    ]
    .spacing(16)
    .into()
}
