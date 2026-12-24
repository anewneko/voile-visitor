use std::collections::HashSet;
use std::fs::{self, Metadata as FileMetadata};
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use super::index::{Change, Index, Record, Stamp};
use super::metadata::Metadata;
use super::paths::{is_ignored, is_indexed_name, is_skipped_dir, join, relative_key, relative_to};
use super::{LibraryError, Progress, ScanReport};
use crate::language::PathFault;

struct Found {
    relative: String,
    stamp: Stamp,
}

pub(crate) fn reconcile(
    index: &mut Index,
    root: &Path,
    under: &str,
    force: bool,
    progress: &mut dyn FnMut(Progress),
) -> Result<ScanReport, LibraryError> {
    ensure_available(root)?;
    let found = walk(root, under).map_err(|source| LibraryError::Unavailable {
        root: root.to_path_buf(),
        source,
    })?;
    let prefix = relative_key(under);
    let stored: Vec<(String, (String, Stamp))> = index
        .stamps()?
        .into_iter()
        .filter(|(key, _)| is_under(key, &prefix))
        .collect();
    let stored_map: std::collections::HashMap<&str, Stamp> = stored
        .iter()
        .map(|(key, (_, stamp))| (key.as_str(), *stamp))
        .collect();
    let pending: Vec<(&Found, bool)> = found
        .iter()
        .filter_map(|item| {
            let known = stored_map
                .get(relative_key(&item.relative).as_str())
                .copied();
            match known {
                Some(stamp) if stamp == item.stamp && !force => None,
                Some(_) => Some((item, false)),
                None => Some((item, true)),
            }
        })
        .collect();
    let mut report = ScanReport::default();
    let mut changes = Vec::with_capacity(pending.len());
    let total = pending.len();
    for (done, (item, new)) in pending.into_iter().enumerate() {
        progress(Progress { done, total });
        if let Some(record) = read_record(root, &item.relative) {
            changes.push(Change::Upsert(record));
            if new {
                report.added += 1;
            } else {
                report.updated += 1;
            }
        }
    }
    progress(Progress { done: total, total });
    let present: HashSet<String> = found
        .iter()
        .map(|item| relative_key(&item.relative))
        .collect();
    for (key, (path, _)) in &stored {
        if !present.contains(key) {
            changes.push(Change::Remove(path.clone()));
            report.removed += 1;
        }
    }
    index.write(&changes)?;
    Ok(report)
}

pub(crate) fn apply(
    index: &mut Index,
    root: &Path,
    changed: &[PathBuf],
) -> Result<ScanReport, LibraryError> {
    ensure_available(root)?;
    let mut report = ScanReport::default();
    let mut seen = HashSet::new();
    for path in changed {
        let Some(relative) = relative_to(root, path) else {
            continue;
        };
        if relative.is_empty() {
            return reconcile(index, root, "", false, &mut |_| {});
        }
        if is_ignored(&relative) || !seen.insert(relative_key(&relative)) {
            continue;
        }
        let step = match fs::symlink_metadata(path) {
            Ok(meta) if meta.is_dir() => reconcile(index, root, &relative, false, &mut |_| {})?,
            Ok(meta) if meta.is_file() && indexed(&relative) => {
                update_one(index, root, &relative, &meta)?
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let mut step = reconcile(index, root, &relative, false, &mut |_| {})?;
                step.merge(remove_one(index, &relative)?);
                step
            }
            _ => ScanReport::default(),
        };
        report.merge(step);
    }
    Ok(report)
}

fn update_one(
    index: &mut Index,
    root: &Path,
    relative: &str,
    meta: &FileMetadata,
) -> Result<ScanReport, LibraryError> {
    let known = super::query::stamp_of(index, relative)?;
    if known == Some(stamp_of(meta)) {
        return Ok(ScanReport::default());
    }
    let Some(record) = read_record(root, relative) else {
        return Ok(ScanReport::default());
    };
    index.write(&[Change::Upsert(record)])?;
    Ok(if known.is_some() {
        ScanReport {
            updated: 1,
            ..ScanReport::default()
        }
    } else {
        ScanReport {
            added: 1,
            ..ScanReport::default()
        }
    })
}

fn remove_one(index: &mut Index, relative: &str) -> Result<ScanReport, LibraryError> {
    if super::query::stamp_of(index, relative)?.is_none() {
        return Ok(ScanReport::default());
    }
    index.write(&[Change::Remove(relative.to_owned())])?;
    Ok(ScanReport {
        removed: 1,
        ..ScanReport::default()
    })
}

fn ensure_available(root: &Path) -> Result<(), LibraryError> {
    match fs::metadata(root) {
        Ok(meta) if meta.is_dir() => Ok(()),
        Ok(_) => Err(LibraryError::Unavailable {
            root: root.to_path_buf(),
            source: PathFault::NotAFolder.into(),
        }),
        Err(source) => Err(LibraryError::Unavailable {
            root: root.to_path_buf(),
            source,
        }),
    }
}

fn is_under(key: &str, prefix: &str) -> bool {
    prefix.is_empty()
        || key
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn indexed(relative: &str) -> bool {
    relative.rsplit('/').next().is_some_and(is_indexed_name)
}

fn walk(root: &Path, under: &str) -> io::Result<Vec<Found>> {
    let mut found = Vec::new();
    let start = join(root, under);
    let entries = match fs::read_dir(&start) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound && !under.is_empty() => {
            return Ok(found);
        }
        Err(error) => return Err(error),
    };
    let mut stack = vec![(under.to_owned(), entries)];
    while let Some((relative, entries)) = stack.pop() {
        for entry in entries.filter_map(Result::ok) {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let name = entry.file_name().to_string_lossy().into_owned();
            let child = if relative.is_empty() {
                name.clone()
            } else {
                format!("{relative}/{name}")
            };
            if kind.is_dir() && !is_skipped_dir(&name) {
                if let Ok(entries) = fs::read_dir(entry.path()) {
                    stack.push((child, entries));
                }
            } else if kind.is_file()
                && is_indexed_name(&name)
                && let Ok(meta) = entry.metadata()
            {
                found.push(Found {
                    relative: child,
                    stamp: stamp_of(&meta),
                });
            }
        }
    }
    Ok(found)
}

fn read_record(root: &Path, relative: &str) -> Option<Record> {
    let path = join(root, relative);
    let stamp = fs::metadata(&path).ok().map(|meta| stamp_of(&meta))?;
    match fs::read(&path) {
        Ok(bytes) => Some(record_from(root, relative, stamp, bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => Some(Record {
            path: relative.to_owned(),
            stamp: Stamp {
                modified: i64::MIN,
                ..stamp
            },
            title: None,
            tags: Vec::new(),
            archived: false,
            problem: Some(format!("無法讀取：{error}")),
            body: String::new(),
            links: Vec::new(),
            anchors: Vec::new(),
        }),
    }
}
fn record_from(root: &Path, relative: &str, stamp: Stamp, bytes: Vec<u8>) -> Record {
    match String::from_utf8(bytes) {
        Ok(text) => {
            let metadata = Metadata::parse(&text);
            let (links, anchors) = crate::graph::index_entries(root, relative, &text);
            Record {
                path: relative.to_owned(),
                stamp,
                title: metadata.title,
                tags: metadata.tags,
                archived: metadata.archived,
                problem: None,
                body: text,
                links,
                anchors,
            }
        }
        Err(_) => Record {
            path: relative.to_owned(),
            stamp,
            title: None,
            tags: Vec::new(),
            archived: false,
            problem: Some("不是 UTF-8 文字".to_owned()),
            body: String::new(),
            links: Vec::new(),
            anchors: Vec::new(),
        },
    }
}

pub(crate) fn stamp_of(meta: &FileMetadata) -> Stamp {
    let modified = meta
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .and_then(|elapsed| i64::try_from(elapsed.as_nanos()).ok())
        .unwrap_or(0);
    Stamp {
        size: meta.len(),
        modified,
    }
}
