use std::fs::{self, DirEntry};
use std::io::{self, ErrorKind};
use std::path::Path;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use voile_core::document::{BlockKind, Document};
use voile_core::library::{Registry, is_indexed_name, outline};
use voile_core::link::{LinkTarget, anchors};
use voile_core::watch::same_path;

use crate::i18n::Phrase;
use crate::i18n::completion::Fault;

pub(crate) type Listed = Result<Vec<Candidate>, Phrase>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Candidate {
    pub(crate) label: String,
    pub(crate) insert: String,
    pub(crate) depth: u8,
    pub(crate) folder: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Section {
    pub(crate) level: u8,
    pub(crate) text: String,
    pub(crate) anchor: String,
}

pub(crate) fn within<T: Send + 'static>(
    limit: Duration,
    work: impl FnOnce() -> Result<T, Phrase> + Send + 'static,
) -> Result<T, Phrase> {
    let (sender, receiver) = mpsc::channel();
    thread::Builder::new()
        .name("voile-completion".to_owned())
        .spawn(move || {
            let _ = sender.send(work());
        })
        .map_err(|error| Fault::BackgroundFailed {
            error: error.into(),
        })?;
    receiver
        .recv_timeout(limit)
        .unwrap_or_else(|error| match error {
            RecvTimeoutError::Timeout => Err(Fault::TimedOut {
                seconds: limit.as_secs(),
            }
            .into()),
            RecvTimeoutError::Disconnected => Err(Fault::Interrupted.into()),
        })
}

pub(crate) fn list_folder(head: &str, stem: &str, separator: char, base: &Path) -> Listed {
    let folder = match LinkTarget::resolve(head, base) {
        LinkTarget::SameDocument { .. } => base.to_path_buf(),
        LinkTarget::File { path, .. } => path,
        LinkTarget::External(_) | LinkTarget::Unsupported(_) => return Ok(Vec::new()),
    };
    let entries = fs::read_dir(&folder).map_err(|error| explain(&folder, error))?;
    let stem = stem.to_lowercase();
    let dotted = stem.starts_with('.');
    let mut candidates: Vec<Candidate> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let insert = escape(&name);
            let matched =
                name.to_lowercase().starts_with(&stem) || insert.to_lowercase().starts_with(&stem);
            if !matched || (!dotted && (name.starts_with('.') || is_hidden(&entry))) {
                return None;
            }
            candidate(&entry, &name, insert, separator)
        })
        .collect();
    candidates.sort_by_cached_key(|candidate| {
        (
            !candidate.folder,
            candidate.label.to_lowercase(),
            candidate.label.clone(),
        )
    });
    Ok(candidates)
}

fn candidate(
    entry: &DirEntry,
    name: &str,
    mut insert: String,
    separator: char,
) -> Option<Candidate> {
    let folder = is_folder(entry);
    if !folder && !is_indexed_name(name.trim_start_matches('.')) {
        return None;
    }
    let mut label = name.to_owned();
    if folder {
        label.push(separator);
        insert.push(separator);
    }
    Some(Candidate {
        label,
        insert,
        depth: 0,
        folder,
    })
}

fn is_folder(entry: &DirEntry) -> bool {
    entry.file_type().is_ok_and(|kind| {
        kind.is_dir()
            || (kind.is_symlink() && fs::metadata(entry.path()).is_ok_and(|meta| meta.is_dir()))
    })
}

#[cfg(windows)]
fn is_hidden(entry: &DirEntry) -> bool {
    use std::os::windows::fs::MetadataExt;

    const HIDDEN: u32 = 0x2;
    entry
        .metadata()
        .is_ok_and(|meta| meta.file_attributes() & HIDDEN != 0)
}

#[cfg(not(windows))]
fn is_hidden(_entry: &DirEntry) -> bool {
    false
}

fn escape(name: &str) -> String {
    let bytes = name.as_bytes();
    let is_hex = |at: usize| bytes.get(at).is_some_and(u8::is_ascii_hexdigit);
    let mut escaped = String::with_capacity(name.len());
    for (at, c) in name.char_indices() {
        match c {
            '#' => escaped.push_str("%23"),
            '%' if is_hex(at + 1) && is_hex(at + 2) => escaped.push_str("%25"),
            c => escaped.push(c),
        }
    }
    escaped
}

fn explain(path: &Path, error: io::Error) -> Phrase {
    let path = path.display().to_string();
    match error.kind() {
        ErrorKind::NotFound => Fault::FolderMissing { path }.into(),
        ErrorKind::PermissionDenied => Fault::FolderDenied { path }.into(),
        _ => Fault::FolderUnreadable {
            path,
            error: error.into(),
        }
        .into(),
    }
}

pub(crate) fn sections_of(document: &Document) -> Vec<Section> {
    let blocks = document.blocks();
    anchors(document)
        .into_iter()
        .filter_map(|anchor| {
            let block = blocks.get(anchor.block)?;
            let BlockKind::Heading { level } = block.kind() else {
                return None;
            };
            Some(Section {
                level,
                text: block.heading_text()?.to_owned(),
                anchor: anchor.name,
            })
        })
        .collect()
}

pub(crate) fn read_sections(
    document: &str,
    base: &Path,
    registry: Option<&Registry>,
) -> Result<Vec<Section>, Phrase> {
    let LinkTarget::File { path, .. } = LinkTarget::resolve(document, base) else {
        return Ok(Vec::new());
    };
    if !path.is_file() {
        return Err(Fault::DocumentMissing {
            path: path.display().to_string(),
        }
        .into());
    }
    if let Some(sections) = registry.and_then(|registry| indexed_sections(registry, &path)) {
        return Ok(sections);
    }
    Document::open(&path)
        .map(|document| sections_of(&document))
        .map_err(Phrase::from)
}

fn indexed_sections(registry: &Registry, path: &Path) -> Option<Vec<Section>> {
    let entry = registry.library_of(path)?;
    let documents = outline(registry, entry, path.parent()?).ok()?;
    let document = documents
        .into_iter()
        .find(|document| same_path(&document.path, path))?;
    Some(
        document
            .headings
            .into_iter()
            .map(|heading| Section {
                level: heading.level,
                text: heading.text,
                anchor: heading.anchor,
            })
            .collect(),
    )
}

pub(crate) fn match_sections(sections: Vec<Section>, stem: &str) -> Vec<Candidate> {
    let stem = stem.to_lowercase();
    sections
        .into_iter()
        .filter(|section| {
            !section.anchor.is_empty()
                && (section.text.to_lowercase().starts_with(&stem)
                    || section.anchor.to_lowercase().starts_with(&stem))
        })
        .map(|section| Candidate {
            label: section.text,
            insert: section.anchor,
            depth: section.level.saturating_sub(1),
            folder: false,
        })
        .collect()
}
