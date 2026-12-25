use voile_core::graph::MovePlan;

use super::{Card, Choice};
use crate::i18n::List;
use crate::i18n::conflict::{Answer, Moving};

pub(super) fn card(plan: &MovePlan) -> Card {
    let name = |path: &std::path::Path| {
        plan.library
            .relative(path)
            .unwrap_or_else(|| path.display().to_string())
    };
    let documents = plan.others.len() + usize::from(plan.moved.rewrite.is_changed());
    let links = plan.moved.rewrite.count
        + plan
            .others
            .iter()
            .map(|edit| edit.rewrite.count)
            .sum::<usize>();
    let note = (!plan.unreadable.is_empty()).then(|| {
        let names: Vec<String> = plan.unreadable.iter().map(|(path, _)| name(path)).collect();
        Moving::Unreadable {
            count: names.len(),
            names: List(names),
        }
        .into()
    });
    Card {
        title: Moving::Title.into(),
        detail: Moving::Detail {
            from: name(&plan.from),
            to: name(&plan.to),
            documents,
            links,
        }
        .into(),
        note,
        choices: vec![
            (Answer::Move, Choice::Move),
            (Answer::Cancel, Choice::Cancel),
        ],
    }
}
