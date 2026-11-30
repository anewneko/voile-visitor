use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq, Eq)]
pub enum LinkTarget {
    File {
        path: PathBuf,
        anchor: Option<String>,
    },
    Anchor(String),
    External(String),
}

pub fn resolve(current: &Path, url: &str) -> LinkTarget {
    if url.contains("://") || url.starts_with("mailto:") {
        return LinkTarget::External(url.to_owned());
    }
    let (path_part, anchor) = match url.split_once('#') {
        Some((path, anchor)) => (path, Some(anchor.to_owned())),
        None => (url, None),
    };
    if path_part.is_empty() {
        return LinkTarget::Anchor(anchor.unwrap_or_default());
    }
    let base = current.parent().unwrap_or_else(|| Path::new("."));
    LinkTarget::File {
        path: normalize(&base.join(path_part)),
        anchor,
    }
}

fn normalize(path: &Path) -> PathBuf {
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                result.pop();
            }
            other => result.push(other),
        }
    }
    result
}

#[derive(Debug, Default)]
pub struct History {
    back: Vec<PathBuf>,
    forward: Vec<PathBuf>,
}

impl History {
    pub fn visit(&mut self, from: PathBuf) {
        self.back.push(from);
        self.forward.clear();
    }

    pub fn back(&mut self, current: PathBuf) -> Option<PathBuf> {
        let previous = self.back.pop()?;
        self.forward.push(current);
        Some(previous)
    }

    pub fn forward(&mut self, current: PathBuf) -> Option<PathBuf> {
        let next = self.forward.pop()?;
        self.back.push(current);
        Some(next)
    }

    pub fn can_go_back(&self) -> bool {
        !self.back.is_empty()
    }

    pub fn can_go_forward(&self) -> bool {
        !self.forward.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{History, LinkTarget, resolve};

    #[test]
    fn resolves_relative_paths_against_current_document() {
        let current = Path::new("/lib/notes/index.md");
        assert_eq!(
            resolve(current, "./sub/deep.md#段落"),
            LinkTarget::File {
                path: PathBuf::from("/lib/notes/sub/deep.md"),
                anchor: Some("段落".to_owned()),
            }
        );
        assert_eq!(
            resolve(current, "../other.md"),
            LinkTarget::File {
                path: PathBuf::from("/lib/other.md"),
                anchor: None,
            }
        );
        assert_eq!(
            resolve(current, "#標題"),
            LinkTarget::Anchor("標題".to_owned())
        );
        assert!(matches!(
            resolve(current, "https://example.com"),
            LinkTarget::External(_)
        ));
    }

    #[test]
    fn back_and_forward_walk_the_history() {
        let mut history = History::default();
        history.visit(PathBuf::from("a.md"));
        history.visit(PathBuf::from("b.md"));
        assert_eq!(
            history.back(PathBuf::from("c.md")),
            Some(PathBuf::from("b.md"))
        );
        assert_eq!(
            history.back(PathBuf::from("b.md")),
            Some(PathBuf::from("a.md"))
        );
        assert!(!history.can_go_back());
        assert_eq!(
            history.forward(PathBuf::from("a.md")),
            Some(PathBuf::from("b.md"))
        );
        history.visit(PathBuf::from("b.md"));
        assert!(!history.can_go_forward());
    }
}
