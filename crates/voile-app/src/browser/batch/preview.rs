use std::path::PathBuf;
use std::sync::Arc;

use iced::Task;
use voile_core::batch::{Preview, ReplacePreview, Skipped, preview_replace};

use super::confirm::{Pending, Work};
use super::{Action, BatchMessage, Panel, batch};
use crate::browser::search::in_background;
use crate::browser::{Browser, Message};

const NO_WORKER: &str = "無法啟動背景工作";

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct ReplaceState {
    pub(crate) find: String,
    pub(crate) with: String,
    pub(crate) loading: bool,
    pub(crate) result: Option<Previewed>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Previewed {
    pub(crate) find: String,
    pub(crate) with: String,
    pub(crate) rows: Vec<Row>,
    pub(crate) unmatched: usize,
    pub(crate) held: Vec<PathBuf>,
    pub(crate) skipped: Vec<Skipped>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Row {
    pub(crate) preview: ReplacePreview,
    pub(crate) include: bool,
}

impl ReplaceState {
    pub(super) fn set_find(&mut self, text: String) {
        self.find = text;
        self.result = None;
    }

    pub(super) fn set_with(&mut self, text: String) {
        self.with = text;
        self.result = None;
    }

    pub(super) fn forget(&mut self) {
        self.result = None;
    }

    pub(super) fn include(&mut self, index: usize, include: bool) {
        if let Some(row) = self
            .result
            .as_mut()
            .and_then(|result| result.rows.get_mut(index))
        {
            row.include = include;
        }
    }
}

impl Previewed {
    pub(crate) fn chosen(&self) -> impl Iterator<Item = &ReplacePreview> {
        self.rows
            .iter()
            .filter(|row| row.include)
            .map(|row| &row.preview)
    }

    fn pending(&self) -> Option<Pending> {
        let chosen: Vec<&ReplacePreview> = self.chosen().collect();
        if chosen.is_empty() {
            return None;
        }
        Some(Pending {
            action: Action::Replace,
            paths: chosen.iter().map(|row| row.path.clone()).collect(),
            work: Work::Replace {
                find: self.find.clone(),
                with: self.with.clone(),
                targets: chosen
                    .iter()
                    .map(|row| (row.path.clone(), row.base))
                    .collect(),
                occurrences: chosen.iter().map(|row| row.count).sum(),
            },
            held: 0,
        })
    }
}

impl Browser {
    pub(super) fn preview_replace(&mut self) -> Task<Message> {
        let paths = self
            .search_page()
            .map_or_else(Vec::new, |page| page.batch.selection.paths());
        let (held, free): (Vec<PathBuf>, Vec<PathBuf>) =
            paths.into_iter().partition(|path| self.holds_changes(path));
        let Some(page) = self.search_page_mut() else {
            return Task::none();
        };
        let serial = page.batch.next_serial();
        let Panel::Replace(state) = &mut page.batch.panel else {
            return Task::none();
        };
        let (find, with) = (state.find.clone(), state.with.clone());
        state.loading = true;
        state.result = None;
        Task::perform(
            in_background(move || {
                preview_replace(&free, &find, &with)
                    .map(|preview| (preview, find, with))
                    .map_err(|error| error.to_string())
            }),
            move |result| {
                let result = result.unwrap_or_else(|| Err(NO_WORKER.to_owned()));
                let result = result
                    .map(|(preview, find, with)| Previewed::new(preview, find, with, held.clone()));
                batch(BatchMessage::Previewed(serial, Arc::new(result)))
            },
        )
    }

    pub(super) fn previewed(&mut self, serial: u64, result: &Result<Previewed, String>) {
        let mut problem = None;
        if let Some(page) = self.search_page_mut()
            && page.batch.is_current(serial)
            && let Panel::Replace(state) = &mut page.batch.panel
        {
            state.loading = false;
            match result {
                Ok(previewed) => state.result = Some(previewed.clone()),
                Err(error) => problem = Some(error.clone()),
            }
        }
        if let Some(error) = problem {
            self.status = Some(format!("無法預覽取代：{error}"));
        }
    }

    pub(super) fn ask_replace(&mut self) {
        let pending = self.search_page().and_then(|page| match &page.batch.panel {
            Panel::Replace(ReplaceState {
                result: Some(previewed),
                ..
            }) => previewed.pending(),
            _ => None,
        });
        if let Some(pending) = pending {
            self.ask_batch(pending);
        }
    }
}

impl Previewed {
    fn new(preview: Preview, find: String, with: String, held: Vec<PathBuf>) -> Self {
        let (rows, unmatched): (Vec<ReplacePreview>, Vec<ReplacePreview>) = preview
            .documents
            .into_iter()
            .partition(|document| document.count > 0);
        Self {
            find,
            with,
            rows: rows
                .into_iter()
                .map(|preview| Row {
                    preview,
                    include: true,
                })
                .collect(),
            unmatched: unmatched.len(),
            held,
            skipped: preview.skipped,
        }
    }
}
