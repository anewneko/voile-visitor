use std::fs;
use std::path::{Path, PathBuf};

use super::assemble::{Assembly, Source};
use super::map::{AnchorMap, Destination, DocumentMap};
use super::relink::{Base, relink};
use super::{FileChange, Operation, OrganizeError, Reorganization, Role, Warning};
use crate::draft::ContentHash;
use crate::graph::{GraphError, PlannedEdit, Rewrite, same_path};
use crate::language::Reason;
use crate::library::{
    FulltextReader, Library, LibraryEntry, Registry, is_ignored, is_indexed_name,
};
use crate::link::{anchors, normalize};

pub(crate) struct Output {
    pub(crate) assembly: Assembly,
    pub(crate) base: Option<ContentHash>,
    pub(crate) role: Role,
}

pub(crate) struct Work {
    pub(crate) entry: LibraryEntry,
    pub(crate) operation: Operation,
    pub(crate) sources: Vec<Source>,
    pub(crate) outputs: Vec<Output>,
    pub(crate) deleted: Vec<usize>,
    pub(crate) warnings: Vec<Warning>,
}

pub(crate) fn absolute(path: &Path) -> Result<PathBuf, GraphError> {
    std::path::absolute(path)
        .map(|path| normalize(&path))
        .map_err(|source| GraphError::Read {
            path: path.to_path_buf(),
            source,
        })
}

pub(crate) fn library_of(registry: &Registry, path: &Path) -> Result<LibraryEntry, GraphError> {
    let entry = registry
        .library_of(path)
        .ok_or_else(|| GraphError::NotInLibrary {
            path: path.to_path_buf(),
        })?
        .clone();
    let mut library = Library::open(&entry, &registry.index_file(&entry))?;
    library.scan(|_| {})?;
    Ok(entry)
}

pub(crate) fn check_member(entry: &LibraryEntry, path: &Path) -> Result<(), GraphError> {
    let relative = entry
        .relative(path)
        .filter(|relative| !relative.is_empty())
        .ok_or_else(|| GraphError::OutsideLibrary {
            path: path.to_path_buf(),
        })?;
    let name = path.file_name().map(|name| name.to_string_lossy());
    if is_ignored(&relative) || !name.is_some_and(|name| is_indexed_name(&name)) {
        return Err(GraphError::Unindexed {
            path: path.to_path_buf(),
        });
    }
    Ok(())
}

pub(crate) fn check_new(entry: &LibraryEntry, path: &Path) -> Result<(), GraphError> {
    check_member(entry, path)?;
    if fs::symlink_metadata(path).is_ok() {
        return Err(GraphError::Exists {
            path: path.to_path_buf(),
        });
    }
    Ok(())
}

pub(crate) fn read(path: &Path) -> Result<Source, GraphError> {
    let bytes = fs::read(path).map_err(|source| GraphError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    let base = ContentHash::of(&bytes);
    let text = String::from_utf8(bytes).map_err(|_| GraphError::NotUtf8 {
        path: path.to_path_buf(),
    })?;
    Ok(Source::new(path.to_path_buf(), text, base))
}

pub(crate) fn finish(
    registry: &Registry,
    work: Work,
    adjust: impl FnOnce(&mut AnchorMap, &[Output]),
) -> Result<Reorganization, OrganizeError> {
    let Work {
        entry,
        operation,
        sources,
        outputs,
        deleted,
        mut warnings,
    } = work;
    let mut map = initial_map(&sources);
    for output in &outputs {
        for (source, old, new) in output.assembly.pairs(&sources) {
            let name = new.unwrap_or_else(|| old.clone());
            if let Some(document) = map.document_mut(&sources[source].path)
                && let Some(slot) = document
                    .headings
                    .iter_mut()
                    .find(|(known, _)| *known == old)
            {
                slot.1 = Destination::new(&output.assembly.path, Some(&name));
            }
        }
    }
    adjust(&mut map, &outputs);
    let root = Some(entry.root());
    let paths: Vec<&Path> = sources.iter().map(|source| source.path.as_path()).collect();
    let mut changes = Vec::new();
    for output in &outputs {
        let text = output.assembly.text();
        let bases = Base::of(&output.assembly.placed(), &paths);
        let relinked = relink(&text, &bases, &output.assembly.path, root, &map);
        note_unknown(&mut warnings, &output.assembly.path, relinked.unknown);
        changes.push(FileChange {
            path: output.assembly.path.clone(),
            base: output.base,
            text: Some(relinked.text),
            role: output.role,
            links: relinked.count,
        });
    }
    for index in deleted {
        changes.push(FileChange {
            path: sources[index].path.clone(),
            base: Some(sources[index].base),
            text: None,
            role: Role::Deleted,
            links: 0,
        });
    }
    changes.sort_by_key(|change| change.role.order());
    let (others, unreadable) =
        referrers(registry, &entry, &changes, &sources, &map, &mut warnings)?;
    Ok(Reorganization {
        library: entry,
        operation,
        changes,
        others,
        unreadable,
        map,
        warnings,
    })
}

fn initial_map(sources: &[Source]) -> AnchorMap {
    AnchorMap {
        documents: sources
            .iter()
            .map(|source| DocumentMap {
                path: source.path.clone(),
                replaced_by: None,
                headings: anchors(&source.document)
                    .into_iter()
                    .map(|anchor| {
                        let destination = Destination::new(&source.path, Some(&anchor.name));
                        (anchor.name, destination)
                    })
                    .collect(),
            })
            .collect(),
    }
}

fn note_unknown(warnings: &mut Vec<Warning>, path: &Path, dests: Vec<String>) {
    if !dests.is_empty() {
        warnings.push(Warning::UnknownAnchors {
            path: path.to_path_buf(),
            dests,
        });
    }
}

type Referrers = (Vec<PlannedEdit>, Vec<(PathBuf, Reason)>);

fn referrers(
    registry: &Registry,
    entry: &LibraryEntry,
    changes: &[FileChange],
    sources: &[Source],
    map: &AnchorMap,
    warnings: &mut Vec<Warning>,
) -> Result<Referrers, OrganizeError> {
    let reader = FulltextReader::open(&registry.index_file(entry), entry.root())
        .map_err(GraphError::from)?;
    let involved = |path: &Path| changes.iter().any(|change| same_path(&change.path, path));
    let mut candidates: Vec<PathBuf> = Vec::new();
    for source in sources {
        let relative = entry.relative(&source.path).unwrap_or_default();
        for referrer in reader.referrers(&relative).map_err(GraphError::from)? {
            let path = referrer.document.path;
            if !involved(&path) && !candidates.iter().any(|known| same_path(known, &path)) {
                candidates.push(path);
            }
        }
    }
    candidates.sort();
    let root = Some(entry.root());
    let mut others = Vec::new();
    let mut unreadable = Vec::new();
    for path in candidates {
        let source = match read(&path) {
            Ok(source) => source,
            Err(error) => {
                unreadable.push((path, Reason::new(error)));
                continue;
            }
        };
        let whole = [Base {
            range: crate::document::SourceRange::new(0, source.text.len()),
            path: Some(path.as_path()),
        }];
        let relinked = relink(&source.text, &whole, &path, root, map);
        note_unknown(warnings, &path, relinked.unknown);
        if relinked.count > 0 {
            others.push(PlannedEdit {
                path,
                base: source.base,
                rewrite: Rewrite {
                    text: relinked.text,
                    count: relinked.count,
                },
            });
        }
    }
    Ok((others, unreadable))
}
