use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use voile_core::document::Document;
use voile_core::library::IndexedDocument;
use voile_core::organize::{
    Insertion, Reorganization, default_split_level, default_split_paths, enclosing_heading,
    file_name_for, heading_levels, section, split_sections, unique_path,
};
use voile_core::watch::same_path;

use crate::browser::tab::TabId;
use crate::i18n;
use crate::i18n::Phrase;

pub(super) const LIST_LIMIT: usize = 200;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Organize {
    pub(super) tab: Option<TabId>,
    pub(super) source: PathBuf,
    pub(super) root: PathBuf,
    pub(super) kind: Kind,
    pub(crate) step: Step,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Step {
    Choose,
    Planning,
    Confirm(Arc<Reorganization>),
    Running,
    Finished(Vec<Phrase>),
    Failed(Phrase),
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Kind {
    Move(MoveForm),
    Split(SplitForm),
    Merge(MergeForm),
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Listed {
    pub(super) path: PathBuf,
    pub(super) relative: String,
    pub(super) title: String,
}

impl Listed {
    pub(super) fn from_indexed(document: IndexedDocument) -> Self {
        Self {
            title: document.display_title(),
            path: document.path,
            relative: document.relative,
        }
    }

    fn matches(&self, filter: &str) -> bool {
        let filter = filter.to_lowercase();
        filter.split_whitespace().all(|word| {
            self.title.to_lowercase().contains(word) || self.relative.to_lowercase().contains(word)
        })
    }
}

pub(super) fn filtered<'a>(
    documents: &'a [Listed],
    filter: &str,
    skip: impl Fn(&Path) -> bool,
) -> Vec<&'a Listed> {
    documents
        .iter()
        .filter(|document| !skip(&document.path) && document.matches(filter))
        .take(LIST_LIMIT)
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct MoveForm {
    pub(super) selected: Range<usize>,
    pub(super) section: Option<(Range<usize>, String)>,
    pub(super) whole_section: bool,
    pub(super) documents: Vec<Listed>,
    pub(super) filter: String,
    pub(super) target: Option<PathBuf>,
    pub(super) headings: Vec<(u8, String)>,
    pub(super) at: Insertion,
    pub(super) new_file: bool,
    pub(super) new_path: String,
}

impl MoveForm {
    pub(super) fn new(
        document: &Document,
        selected: Range<usize>,
        whole_section: bool,
        documents: Vec<Listed>,
        source: &Path,
        root: &Path,
    ) -> Self {
        let section = enclosing_heading(document, selected.start).map(|heading| {
            let title = document.blocks()[heading]
                .heading_text()
                .unwrap_or_default()
                .trim()
                .to_owned();
            (section(document, heading), title)
        });
        let title = document.blocks()[selected.clone()]
            .iter()
            .find_map(|block| block.heading_text())
            .unwrap_or_default();
        let dir = source.parent().unwrap_or(Path::new(""));
        let new_path = unique_path(dir, &file_name_for(title, i18n::language()), &[]);
        let new_path = new_path
            .strip_prefix(root)
            .map_or_else(|_| new_path.display().to_string(), slashed);
        Self {
            whole_section: whole_section && section.is_some(),
            selected,
            section,
            documents,
            filter: String::new(),
            target: None,
            headings: Vec::new(),
            at: Insertion::End,
            new_file: false,
            new_path,
        }
    }

    pub(super) fn blocks(&self) -> Range<usize> {
        match (&self.section, self.whole_section) {
            (Some((range, _)), true) => range.clone(),
            _ => self.selected.clone(),
        }
    }

    pub(super) fn choose(&mut self, path: PathBuf) {
        let text = fs::read_to_string(&path).unwrap_or_default();
        let document = Document::new(text);
        self.headings = document
            .blocks()
            .iter()
            .filter_map(|block| match block.kind() {
                voile_core::document::BlockKind::Heading { level } => {
                    Some((level, block.heading_text().unwrap_or_default().to_owned()))
                }
                _ => None,
            })
            .collect();
        self.at = Insertion::End;
        self.target = Some(path);
        self.new_file = false;
    }

    pub(super) fn ready(&self) -> bool {
        if self.new_file {
            !self.new_path.trim().is_empty()
        } else {
            self.target.is_some()
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct SplitForm {
    pub(super) levels: Vec<(u8, usize)>,
    pub(super) level: u8,
    pub(super) titles: Vec<String>,
    pub(super) folder: PathBuf,
    pub(super) names: Vec<String>,
}

impl SplitForm {
    pub(super) fn new(document: &Document, source: &Path) -> Option<Self> {
        let level = default_split_level(document)?;
        let mut form = Self {
            levels: heading_levels(document),
            level,
            titles: Vec::new(),
            folder: PathBuf::new(),
            names: Vec::new(),
        };
        form.set_level(document, source, level);
        Some(form)
    }

    pub(super) fn set_level(&mut self, document: &Document, source: &Path, level: u8) {
        let sections = split_sections(document, level);
        let paths = default_split_paths(source, &sections, i18n::language());
        self.level = level;
        self.titles = sections.into_iter().map(|section| section.title).collect();
        self.folder = paths
            .first()
            .and_then(|path| path.parent())
            .map_or_default(Path::to_path_buf);
        self.names = paths
            .iter()
            .map(|path| {
                path.file_stem()
                    .map_or_default(|stem| stem.to_string_lossy().into_owned())
            })
            .collect();
    }

    pub(super) fn paths(&self) -> Vec<PathBuf> {
        self.names
            .iter()
            .map(|name| {
                self.folder
                    .join(format!("{}.md", file_name_for(name, i18n::language())))
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct MergeForm {
    pub(super) order: Vec<Listed>,
    pub(super) documents: Vec<Listed>,
    pub(super) filter: String,
    pub(super) demote: bool,
    pub(super) redirect: bool,
}

impl MergeForm {
    pub(super) fn new(source: &Path, documents: Vec<Listed>) -> Self {
        let first = documents
            .iter()
            .find(|document| same_path(&document.path, source))
            .cloned();
        Self {
            order: first.into_iter().collect(),
            documents,
            filter: String::new(),
            demote: false,
            redirect: false,
        }
    }

    pub(super) fn add(&mut self, path: &Path) {
        if self.order.iter().any(|known| same_path(&known.path, path)) {
            return;
        }
        if let Some(found) = self
            .documents
            .iter()
            .find(|document| same_path(&document.path, path))
        {
            self.order.push(found.clone());
        }
    }

    pub(super) fn shift(&mut self, index: usize, up: bool) {
        let other = if up {
            index.checked_sub(1)
        } else {
            Some(index + 1)
        };
        if let Some(other) = other.filter(|other| *other < self.order.len())
            && index < self.order.len()
        {
            self.order.swap(index, other);
        }
    }
}

fn slashed(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

pub(super) fn resolve_new(root: &Path, text: &str) -> PathBuf {
    let trimmed = text.trim().trim_start_matches(['/', '\\']);
    let mut path = trimmed
        .split(['/', '\\'])
        .fold(root.to_path_buf(), |path, part| path.join(part));
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy().to_lowercase());
    if !matches!(extension.as_deref(), Some("md" | "markdown")) {
        let mut name = path.file_name().unwrap_or_default().to_os_string();
        name.push(".md");
        path.set_file_name(name);
    }
    path
}
