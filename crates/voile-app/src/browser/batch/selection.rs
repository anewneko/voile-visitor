use std::path::{Path, PathBuf};

use voile_core::library::{IndexedDocument, tag_key};
use voile_core::watch::same_path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SelectedDocument {
    pub(crate) path: PathBuf,
    pub(crate) title: String,
    pub(crate) relative: String,
    pub(crate) tags: Vec<String>,
    pub(crate) archived: bool,
}

impl SelectedDocument {
    pub(crate) fn of(document: &IndexedDocument) -> Self {
        Self {
            path: document.path.clone(),
            title: document.display_title(),
            relative: document.relative.clone(),
            tags: document.tags.clone(),
            archived: document.archived,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct BatchSelection {
    documents: Vec<SelectedDocument>,
}

impl BatchSelection {
    pub(crate) fn len(&self) -> usize {
        self.documents.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.documents.is_empty()
    }

    pub(crate) fn documents(&self) -> &[SelectedDocument] {
        &self.documents
    }

    pub(crate) fn paths(&self) -> Vec<PathBuf> {
        self.documents()
            .iter()
            .map(|document| document.path.clone())
            .collect()
    }

    pub(crate) fn contains(&self, path: &Path) -> bool {
        self.find(path).is_some()
    }

    pub(crate) fn get(&self, path: &Path) -> Option<&SelectedDocument> {
        self.find(path).map(|index| &self.documents[index])
    }

    pub(crate) fn set(&mut self, document: &IndexedDocument, selected: bool) {
        match (self.find(&document.path), selected) {
            (None, true) => self.documents.push(SelectedDocument::of(document)),
            (Some(index), false) => {
                self.documents.remove(index);
            }
            _ => {}
        }
    }

    pub(crate) fn select_all<'a>(
        &mut self,
        documents: impl IntoIterator<Item = &'a IndexedDocument>,
    ) {
        for document in documents {
            self.set(document, true);
        }
    }

    pub(crate) fn clear(&mut self) {
        self.documents.clear();
    }

    pub(crate) fn remove(&mut self, paths: &[PathBuf]) {
        self.documents
            .retain(|document| !paths.iter().any(|path| same_path(path, &document.path)));
    }

    pub(crate) fn ordered<'a>(
        &self,
        shown: impl IntoIterator<Item = &'a IndexedDocument>,
    ) -> Vec<PathBuf> {
        let mut paths: Vec<PathBuf> = Vec::new();
        let shown = shown.into_iter().map(|document| &document.path);
        let selected = self.documents.iter().map(|document| &document.path);
        for path in shown.filter(|path| self.contains(path)).chain(selected) {
            if !paths.iter().any(|known| same_path(known, path)) {
                paths.push(path.clone());
            }
        }
        paths
    }

    pub(crate) fn outside<'a>(
        &self,
        shown: impl IntoIterator<Item = &'a IndexedDocument>,
    ) -> usize {
        let shown: Vec<&Path> = shown
            .into_iter()
            .map(|document| document.path.as_path())
            .collect();
        self.documents
            .iter()
            .filter(|document| !shown.iter().any(|path| same_path(path, &document.path)))
            .count()
    }

    pub(crate) fn update<'a>(&mut self, shown: impl IntoIterator<Item = &'a IndexedDocument>) {
        for document in shown {
            if let Some(index) = self.find(&document.path) {
                self.documents[index] = SelectedDocument::of(document);
            }
        }
    }

    pub(crate) fn tags(&self) -> Vec<(String, usize)> {
        let mut found: Vec<(String, usize)> = Vec::new();
        for tag in self.documents.iter().flat_map(|document| &document.tags) {
            match found
                .iter_mut()
                .find(|(known, _)| tag_key(known) == tag_key(tag))
            {
                Some((_, count)) => *count += 1,
                None => found.push((tag.clone(), 1)),
            }
        }
        found.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| tag_key(&a.0).cmp(&tag_key(&b.0)))
        });
        found
    }

    fn find(&self, path: &Path) -> Option<usize> {
        self.documents
            .iter()
            .position(|document| same_path(&document.path, path))
    }
}
