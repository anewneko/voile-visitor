use std::path::{Component, Path, PathBuf};

/// 視為 Markdown 的副檔名（小寫，不含 `.`）。
pub const MARKDOWN_EXTENSIONS: [&str; 6] = ["md", "markdown", "mdown", "mkd", "mkdn", "mdwn"];

/// 副檔名是否為 Markdown（`md`、`markdown` 等，不分大小寫）。
pub fn is_markdown_path(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            MARKDOWN_EXTENSIONS
                .iter()
                .any(|known| known.eq_ignore_ascii_case(extension))
        })
}

/// 只依字面整理路徑：去掉 `.`、把 `..` 與前一層抵銷；不讀取檔案系統，也不跟隨捷徑。
///
/// 開頭無法抵銷的 `..` 會保留（相對路徑），已到根目錄的 `..` 則忽略。
pub fn normalize(path: &Path) -> PathBuf {
    let mut parts: Vec<Component<'_>> = Vec::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => match parts.last() {
                Some(Component::Normal(_)) => {
                    parts.pop();
                }
                Some(Component::RootDir | Component::Prefix(_)) => {}
                Some(Component::ParentDir | Component::CurDir) | None => parts.push(component),
            },
            other => parts.push(other),
        }
    }
    parts.iter().collect()
}
