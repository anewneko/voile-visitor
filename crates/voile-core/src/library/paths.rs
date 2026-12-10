use std::path::{Component, Path, PathBuf};

use crate::draft::ContentHash;
use crate::link::normalize;

const EXTENSIONS: [&str; 2] = ["md", "markdown"];
const SKIPPED_DIRS: [&str; 1] = ["node_modules"];

/// 檔名是否會被收進書庫：副檔名是 `md` 或 `markdown`（不分大小寫），而且不是以 `.` 開頭的隱藏檔。
pub fn is_indexed_name(name: &str) -> bool {
    if name.starts_with('.') {
        return false;
    }
    Path::new(name)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            EXTENSIONS
                .iter()
                .any(|known| known.eq_ignore_ascii_case(extension))
        })
}

/// 掃描時是否跳過這個資料夾：名稱以 `.` 開頭（`.git`、`.obsidian` 等）或是 `node_modules`。
pub fn is_skipped_dir(name: &str) -> bool {
    name.starts_with('.') || SKIPPED_DIRS.contains(&name)
}

pub(crate) fn path_key(path: &Path) -> String {
    let text = path.to_string_lossy();
    if cfg!(windows) {
        text.replace('/', "\\").to_lowercase()
    } else {
        text.into_owned()
    }
}

pub(crate) fn relative_key(relative: &str) -> String {
    if cfg!(windows) {
        relative.to_lowercase()
    } else {
        relative.to_owned()
    }
}

pub(crate) fn normalize_root(path: &Path) -> std::io::Result<PathBuf> {
    let absolute = std::path::absolute(path)?;
    Ok(normalize(&absolute))
}

pub(crate) fn id_of(root: &Path) -> String {
    ContentHash::of(path_key(root)).to_hex()
}

pub(crate) fn relative_to(root: &Path, path: &Path) -> Option<String> {
    let path = normalize(path);
    let root_parts: Vec<Component<'_>> = root.components().collect();
    let mut parts = path.components();
    for expected in &root_parts {
        let actual = parts.next()?;
        if !same_component(expected, &actual) {
            return None;
        }
    }
    let rest: Vec<String> = parts
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect();
    Some(rest.join("/"))
}

pub(crate) fn contains(root: &Path, path: &Path) -> bool {
    relative_to(root, path).is_some()
}

pub(crate) fn is_ignored(relative: &str) -> bool {
    relative.split('/').any(is_skipped_dir)
}

pub(crate) fn join(root: &Path, relative: &str) -> PathBuf {
    relative
        .split('/')
        .filter(|part| !part.is_empty())
        .fold(root.to_path_buf(), |path, part| path.join(part))
}

fn same_component(a: &Component<'_>, b: &Component<'_>) -> bool {
    let text = |part: &Component<'_>| part.as_os_str().to_string_lossy().replace('/', "\\");
    if cfg!(windows) {
        text(a).to_lowercase() == text(b).to_lowercase()
    } else {
        a == b
    }
}
