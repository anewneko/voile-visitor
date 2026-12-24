use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use iced::Task;
use voile_core::document::Document;
use voile_core::organize::{
    MergeOptions, Reorganization, Target, plan_merge, plan_move_blocks, plan_split,
};

use super::form::{Kind, Organize, Step, resolve_new};
use super::{Edit, OrganizeMessage, organizing};
use crate::browser::search::in_background;
use crate::browser::{Browser, Message};
use crate::i18n::common::Common;
use crate::i18n::{self, Phrase};

enum Request {
    Move {
        source: PathBuf,
        blocks: std::ops::Range<usize>,
        target: Target,
    },
    Split {
        source: PathBuf,
        level: u8,
        paths: Vec<PathBuf>,
    },
    Merge {
        paths: Vec<PathBuf>,
        options: MergeOptions,
    },
}

impl Browser {
    pub(super) fn edit_organize(&mut self, edit: Edit) {
        let Some(organize) = self.organize_form() else {
            return;
        };
        if organize.step != Step::Choose {
            return;
        }
        let source = organize.source.clone();
        match (&mut organize.kind, edit) {
            (Kind::Move(form), Edit::WholeSection(whole)) => {
                form.whole_section = whole && form.section.is_some();
            }
            (Kind::Move(form), Edit::Filter(filter)) => form.filter = filter,
            (Kind::Merge(form), Edit::Filter(filter)) => form.filter = filter,
            (Kind::Move(form), Edit::Target(path)) => form.choose(path),
            (Kind::Move(form), Edit::NewFile(new)) => form.new_file = new,
            (Kind::Move(form), Edit::NewPath(text)) => {
                form.new_path = text;
                form.new_file = true;
            }
            (Kind::Move(form), Edit::Insert(at)) => form.at = at,
            (Kind::Split(form), Edit::Level(level)) => {
                let text = fs::read_to_string(&source).unwrap_or_default();
                form.set_level(&Document::new(text), &source, level);
            }
            (Kind::Split(form), Edit::Name(index, name)) => {
                if let Some(slot) = form.names.get_mut(index) {
                    *slot = name;
                }
            }
            (Kind::Merge(form), Edit::Add(path)) => form.add(&path),
            (Kind::Merge(form), Edit::Remove(index)) => {
                if index < form.order.len() && form.order.len() > 1 {
                    form.order.remove(index);
                }
            }
            (Kind::Merge(form), Edit::Shift(index, up)) => form.shift(index, up),
            (Kind::Merge(form), Edit::Demote(demote)) => form.demote = demote,
            (Kind::Merge(form), Edit::Redirect(redirect)) => form.redirect = redirect,
            _ => {}
        }
    }

    pub(super) fn plan_organize(&mut self) -> Task<Message> {
        let Some(registry) = self.libraries.registry().cloned() else {
            return Task::none();
        };
        let Some(organize) = self.organize_form() else {
            return Task::none();
        };
        let Some(request) = request(organize) else {
            return Task::none();
        };
        organize.step = Step::Planning;
        let language = i18n::language();
        Task::perform(
            in_background(move || {
                let planned = match request {
                    Request::Move {
                        source,
                        blocks,
                        target,
                    } => plan_move_blocks(&registry, &source, blocks, &target),
                    Request::Split {
                        source,
                        level,
                        paths,
                    } => plan_split(&registry, &source, level, &paths),
                    Request::Merge { paths, options } => {
                        plan_merge(&registry, &paths, options, language)
                    }
                };
                planned.map_err(Phrase::from)
            }),
            |plan| {
                let plan = plan.unwrap_or_else(|| Err(Common::NoBackground.into()));
                organizing(OrganizeMessage::Planned(Arc::new(plan)))
            },
        )
    }

    pub(super) fn planned(&mut self, plan: &Result<Reorganization, Phrase>) {
        let step = match plan {
            Ok(plan) => match self.held(&involved(plan)) {
                Some(problem) => Step::Failed(problem),
                None => Step::Confirm(Arc::new(plan.clone())),
            },
            Err(error) => Step::Failed(error.clone()),
        };
        if let Some(organize) = self.organize_form()
            && organize.step == Step::Planning
        {
            organize.step = step;
        }
    }
}

pub(super) fn involved(plan: &Reorganization) -> Vec<PathBuf> {
    plan.changes
        .iter()
        .map(|change| change.path.clone())
        .chain(plan.others.iter().map(|edit| edit.path.clone()))
        .collect()
}

fn request(organize: &Organize) -> Option<Request> {
    let source = organize.source.clone();
    match &organize.kind {
        Kind::Move(form) => {
            if !form.ready() {
                return None;
            }
            let target = if form.new_file {
                Target::New(resolve_new(&organize.root, &form.new_path))
            } else {
                Target::Existing {
                    path: form.target.clone()?,
                    at: form.at,
                }
            };
            Some(Request::Move {
                source,
                blocks: form.blocks(),
                target,
            })
        }
        Kind::Split(form) => Some(Request::Split {
            source,
            level: form.level,
            paths: form.paths(),
        }),
        Kind::Merge(form) => (form.order.len() >= 2).then(|| Request::Merge {
            paths: form
                .order
                .iter()
                .map(|listed| listed.path.clone())
                .collect(),
            options: MergeOptions {
                demote: form.demote,
                redirect: form.redirect,
            },
        }),
    }
}
