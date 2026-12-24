pub(super) struct Allowed {
    pub(super) path: &'static str,
    pub(super) text: &'static str,
    pub(super) reason: &'static str,
}

pub(super) const ALLOWED: &[Allowed] = &[
    Allowed {
        path: "crates/voile-app/src/browser/mod.rs",
        text: "ヴワルビジター",
        reason: "產品的日文名稱，所有語言都一樣",
    },
    Allowed {
        path: "crates/voile-app/src/browser/marking/mod.rs",
        text: "「{joined}」",
        reason: "搜尋語法的引號，把選取的文字當成一整段來找",
    },
    Allowed {
        path: "crates/voile-app/src/browser/marking/mod.rs",
        text: "「",
        reason: "選取的文字裡已經有搜尋語法的引號",
    },
    Allowed {
        path: "crates/voile-app/src/browser/marking/mod.rs",
        text: "」",
        reason: "選取的文字裡已經有搜尋語法的引號",
    },
    Allowed {
        path: "crates/voile-core/src/library/scan.rs",
        text: "無法讀取：{error}",
        reason: "存進索引，只有 MCP 會顯示",
    },
    Allowed {
        path: "crates/voile-core/src/library/scan.rs",
        text: "不是 UTF-8 文字",
        reason: "存進索引，只有 MCP 會顯示",
    },
    Allowed {
        path: "crates/voile-core/src/privacy/mod.rs",
        text: "（已遮蔽）",
        reason: "MCP 給 AI 看的遮蔽文字，介面不顯示",
    },
    Allowed {
        path: "crates/voile-core/src/draft/hash.rs",
        text: "雜湊值必須是 64 個十六進位字元",
        reason: "草稿檔損毀時的技術細節，serde 只能帶文字",
    },
    Allowed {
        path: "crates/voile-core/src/search/query.rs",
        text: "「",
        reason: "使用者輸入的引號",
    },
    Allowed {
        path: "crates/voile-core/src/search/query.rs",
        text: "」",
        reason: "使用者輸入的引號",
    },
    Allowed {
        path: "crates/voile-core/src/tags/input.rs",
        text: "「",
        reason: "使用者輸入的引號",
    },
    Allowed {
        path: "crates/voile-core/src/tags/input.rs",
        text: "」",
        reason: "使用者輸入的引號",
    },
    Allowed {
        path: "crates/voile-core/src/tags/input.rs",
        text: "，",
        reason: "使用者輸入的分隔字元",
    },
    Allowed {
        path: "crates/voile-core/src/tags/input.rs",
        text: "、",
        reason: "使用者輸入的分隔字元",
    },
];

pub(super) const PENDING: [&[&str]; 3] = [LIBRARY, LINKS, RENDERING];

const LIBRARY: &[&str] = &[
    "crates/voile-app/src/browser/bookmarks/",
    "crates/voile-app/src/browser/create/",
    "crates/voile-app/src/browser/delete/",
    "crates/voile-app/src/browser/library/",
    "crates/voile-app/src/browser/outline/",
    "crates/voile-app/src/browser/rename/",
    "crates/voile-app/src/browser/search/",
    "crates/voile-app/src/browser/tagging/",
];

const LINKS: &[&str] = &[
    "crates/voile-app/src/browser/batch/",
    "crates/voile-app/src/browser/links/",
    "crates/voile-app/src/browser/organize/",
];

const RENDERING: &[&str] = &[
    "crates/voile-app/src/browser/imaging/",
    "crates/voile-app/src/editor/",
    "crates/voile-app/src/images/",
    "crates/voile-app/src/render/",
    "crates/voile-app/src/theme/",
];
