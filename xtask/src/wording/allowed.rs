pub(super) struct Allowed {
    pub(super) path: &'static str,
    pub(super) text: &'static str,
    pub(super) reason: &'static str,
}

pub(super) const ALLOWED: &[Allowed] = &[Allowed {
    path: "crates/voile-app/src/browser/mod.rs",
    text: "ヴワルビジター",
    reason: "產品的日文名稱，所有語言都一樣",
}];

pub(super) const PENDING: [&[&str]; 5] = [CORE, WINDOW, LIBRARY, LINKS, RENDERING];

const CORE: &[&str] = &[
    "crates/voile-core/src/batch/",
    "crates/voile-core/src/delete/",
    "crates/voile-core/src/draft/",
    "crates/voile-core/src/library/",
    "crates/voile-core/src/organize/",
    "crates/voile-core/src/privacy/",
    "crates/voile-core/src/search/",
    "crates/voile-core/src/tags/",
];

const WINDOW: &[&str] = &[
    "crates/voile-app/src/browser/chrome.rs",
    "crates/voile-app/src/browser/closing.rs",
    "crates/voile-app/src/browser/comparing.rs",
    "crates/voile-app/src/browser/completion/",
    "crates/voile-app/src/browser/dialog/",
    "crates/voile-app/src/browser/find/",
    "crates/voile-app/src/browser/instance.rs",
    "crates/voile-app/src/browser/lock.rs",
    "crates/voile-app/src/browser/marking/",
    "crates/voile-app/src/browser/menu/",
    "crates/voile-app/src/browser/mod.rs",
    "crates/voile-app/src/browser/mode.rs",
    "crates/voile-app/src/browser/navigation.rs",
    "crates/voile-app/src/browser/saving.rs",
    "crates/voile-app/src/browser/session.rs",
    "crates/voile-app/src/browser/sidebar/",
    "crates/voile-app/src/browser/split/",
    "crates/voile-app/src/browser/tab.rs",
    "crates/voile-app/src/browser/tab_menu/",
    "crates/voile-app/src/browser/tabs.rs",
    "crates/voile-app/src/browser/update.rs",
    "crates/voile-app/src/browser/view.rs",
    "crates/voile-app/src/browser/watching.rs",
    "crates/voile-app/src/browser/zoom/",
    "crates/voile-app/src/conflict/",
];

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
