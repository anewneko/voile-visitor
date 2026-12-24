use std::path::Path;

use super::Replacement;
use crate::document::Document;
use crate::graph::dest::{Written, resolve, same_path};
use crate::graph::extract::{Link, LinkKind, links};
use crate::graph::rewrite::{Rewrite, rewrite};
use crate::graph::{BrokenTarget, has_anchor};

#[derive(Default)]
pub(super) struct Found {
    pub(super) lost: usize,
    pub(super) unwritable: usize,
}

impl Found {
    pub(super) fn count(
        text: &str,
        path: &Path,
        root: &Path,
        target: &BrokenTarget,
        names: &[String],
    ) -> Self {
        let mut found = Self::default();
        for link in links(&Document::new(text)) {
            if !reaches(&link, path, root, target) {
                continue;
            }
            let anchor = resolve(&link.dest, path, Some(root)).and_then(|link| link.anchor);
            if link.dest_range.is_none() {
                found.unwritable += 1;
            } else if target.heading.is_none()
                && anchor.is_some_and(|anchor| !has_anchor(names, &anchor))
            {
                found.lost += 1;
            }
        }
        found
    }
}

fn reaches(link: &Link, path: &Path, root: &Path, target: &BrokenTarget) -> bool {
    link.kind != LinkKind::Image
        && resolve(&link.dest, path, Some(root)).is_some_and(|found| {
            same_path(&found.path, &target.path) && target.takes(found.anchor.as_deref())
        })
}

pub(super) fn rewritten(
    text: &str,
    path: &Path,
    root: &Path,
    target: &BrokenTarget,
    replacement: &Replacement,
) -> Rewrite {
    let dir = path.parent().unwrap_or(Path::new(""));
    rewrite(text, |link, raw| {
        if !reaches(link, path, root, target) {
            return None;
        }
        let written = Written::parse(raw, Some(root));
        Some(match replacement {
            Replacement::Document(to) => written.retarget(dir, Some(root), to, link.angled),
            Replacement::Heading(anchor) => {
                let kept = &raw[..raw.find('#')?];
                format!("{kept}{}", written.with_anchor(Some(anchor)).fragment())
            }
        })
    })
}
