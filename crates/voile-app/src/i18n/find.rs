use super::messages;

messages! {
    pub(crate) enum Find {
        Input => { zh: "在頁面中尋找", en: "Find in page", ja: "ページ内検索" },
        Position { current: usize, total: usize } => {
            zh: "第 {current}／{total} 處",
            en: "{current} of {total}",
            ja: "{current}／{total} か所目",
        },
        Nothing => { zh: "找不到", en: "No matches", ja: "見つかりません" },
        Previous => {
            zh: "上一處（Shift+Enter、Shift+F3）",
            en: "Previous match (Shift+Enter, Shift+F3)",
            ja: "前へ（Shift+Enter、Shift+F3）",
        },
        Next => {
            zh: "下一處（Enter、F3）",
            en: "Next match (Enter, F3)",
            ja: "次へ（Enter、F3）",
        },
        Close => {
            zh: "關閉搜尋列（Esc）",
            en: "Close the find bar (Esc)",
            ja: "検索バーを閉じる（Esc）",
        },
        NotInSource => {
            zh: "原始文字不能頁內搜尋，請先切回「編輯」或「鎖定」",
            en: "Find in page isn't available in Source. Switch to Edit or Locked first.",
            ja: "ソースではページ内検索を使えません。先に「編集」か「ロック」に切り替えてください。",
        },
    }
}
