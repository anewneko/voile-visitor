use std::path::Path;

use super::assemble::Placed;
use super::map::{AnchorMap, Lookup};
use crate::document::{Document, SourceRange};
use crate::graph::{Written, links, resolve, same_path};

pub(crate) struct Relinked {
    pub(crate) text: String,
    pub(crate) count: usize,
    pub(crate) unknown: Vec<String>,
}

pub(crate) struct Base<'a> {
    pub(crate) range: SourceRange,
    pub(crate) path: Option<&'a Path>,
}

impl<'a> Base<'a> {
    pub(crate) fn of(placed: &[Placed], paths: &'a [&'a Path]) -> Vec<Self> {
        placed
            .iter()
            .map(|placed| Base {
                range: placed.range,
                path: placed.origin.map(|origin| paths[origin.source]),
            })
            .collect()
    }
}

pub(crate) fn relink(
    text: &str,
    bases: &[Base<'_>],
    path: &Path,
    root: Option<&Path>,
    map: &AnchorMap,
) -> Relinked {
    let document = Document::new(text);
    let dir = path.parent().unwrap_or(Path::new(""));
    let mut replacements: Vec<(SourceRange, String)> = Vec::new();
    let mut unknown = Vec::new();
    for link in links(&document) {
        let Some(range) = link.dest_range else {
            continue;
        };
        let base = bases
            .iter()
            .find(|base| base.range.start <= link.span.start && link.span.start < base.range.end)
            .and_then(|base| base.path);
        let Some(base) = base else {
            continue;
        };
        let Some(resolved) = resolve(&link.dest, base, root) else {
            continue;
        };
        let raw = &text[range.to_range()];
        let (target, anchor, anchor_changed) =
            match map.lookup(&resolved.path, resolved.anchor.as_deref()) {
                Lookup::Moved(destination) => {
                    let changed = destination.anchor != resolved.anchor;
                    (destination.path, destination.anchor, changed)
                }
                lookup => {
                    if let Lookup::Unknown(_) = lookup {
                        unknown.push(link.dest.clone());
                    }
                    let target = match lookup {
                        Lookup::Unknown(Some(destination)) => destination.path,
                        _ => resolved.path.clone(),
                    };
                    (target, resolved.anchor.clone(), false)
                }
            };
        let still = resolve(&link.dest, path, root);
        let unchanged =
            !anchor_changed && still.is_some_and(|still| same_path(&still.path, &target));
        if unchanged {
            continue;
        }
        let mut written = Written::parse(raw, root);
        if anchor_changed {
            written = written.with_anchor(anchor.as_deref());
        }
        let new = if same_path(&target, path) && anchor.is_some() {
            written.fragment().to_owned()
        } else {
            written.retarget(dir, root, &target, link.angled)
        };
        if new != raw {
            replacements.push((range, new));
        }
    }
    let count = replacements.len();
    let mut result = text.to_owned();
    for (range, new) in replacements.into_iter().rev() {
        result.replace_range(range.to_range(), &new);
    }
    Relinked {
        text: result,
        count,
        unknown,
    }
}
