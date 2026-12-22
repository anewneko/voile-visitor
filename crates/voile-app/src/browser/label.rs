use std::ffi::OsStr;
use std::path::{Component, Path};

use voile_core::watch::same_path;

use super::Browser;
use super::tab::Tab;

impl Browser {
    pub(super) fn marked_label(&self, tab: &Tab) -> String {
        let mut label = self.label(tab);
        if tab.locked && tab.is_document() {
            label = format!("🔒 {label}");
        }
        if tab.is_modified() {
            format!("● {label}")
        } else {
            label
        }
    }

    fn label(&self, tab: &Tab) -> String {
        let name = tab.title();
        let namesakes: Vec<&Path> = self
            .tabs
            .iter()
            .filter(|other| other.title() == name && !same_path(other.path(), tab.path()))
            .filter(|other| other.is_document())
            .map(Tab::path)
            .collect();
        match folder_hint(tab.path(), &namesakes) {
            Some(folder) => format!("{name} · {folder}"),
            None => name,
        }
    }
}

fn folder_hint(path: &Path, namesakes: &[&Path]) -> Option<String> {
    if namesakes.is_empty() {
        return None;
    }
    let own = folders(path);
    let others: Vec<Vec<&OsStr>> = namesakes.iter().map(|other| folders(other)).collect();
    let depth = (1..=own.len())
        .find(|&depth| {
            let tail = &own[own.len() - depth..];
            others.iter().all(|other| !other.ends_with(tail))
        })
        .unwrap_or(own.len());
    let shown: Vec<String> = own[own.len() - depth..]
        .iter()
        .map(|part| part.to_string_lossy().into_owned())
        .collect();
    (!shown.is_empty()).then(|| shown.join("\\"))
}

fn folders(path: &Path) -> Vec<&OsStr> {
    let Some(parent) = path.parent() else {
        return Vec::new();
    };
    parent
        .components()
        .filter_map(|component| match component {
            Component::Normal(name) => Some(name),
            Component::Prefix(prefix) => Some(prefix.as_os_str()),
            Component::RootDir | Component::CurDir | Component::ParentDir => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::folder_hint;

    fn hint(path: &str, others: &[&str]) -> Option<String> {
        let others: Vec<PathBuf> = others.iter().map(PathBuf::from).collect();
        let others: Vec<&std::path::Path> = others.iter().map(PathBuf::as_path).collect();
        folder_hint(&PathBuf::from(path), &others)
    }

    #[test]
    fn unique_names_need_no_folder() {
        assert_eq!(hint(r"C:\筆記\a.md", &[]), None);
    }

    #[test]
    fn the_nearest_differing_folder_is_shown() {
        assert_eq!(
            hint(r"C:\筆記\工作\README.md", &[r"C:\筆記\私人\README.md"]),
            Some("工作".to_owned())
        );
        assert_eq!(
            hint(r"C:\甲\docs\README.md", &[r"C:\乙\docs\README.md"]),
            Some(r"甲\docs".to_owned())
        );
        assert_eq!(
            hint(
                r"C:\專案\README.md",
                &[r"C:\專案\sub\README.md", r"D:\專案\README.md"]
            ),
            Some(r"C:\專案".to_owned())
        );
    }

    #[test]
    fn a_folder_that_is_a_suffix_of_another_shows_its_whole_path() {
        assert_eq!(
            hint(r"C:\docs\a.md", &[r"C:\x\docs\a.md"]),
            Some(r"C:\docs".to_owned())
        );
    }
}
