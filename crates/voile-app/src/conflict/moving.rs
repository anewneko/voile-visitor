use voile_core::graph::MovePlan;

use super::{Card, Choice};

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
        format!(
            "另有 {} 份文件連到它，但無法讀取，不會更新：{}",
            names.len(),
            names.join("、")
        )
    });
    Card {
        title: "改名／移動文件".to_owned(),
        detail: format!(
            "把 {} 移到 {}，並更新 {documents} 份文件中的 {links} 個連結。",
            name(&plan.from),
            name(&plan.to)
        ),
        note,
        choices: vec![("移動", Choice::Move), ("取消", Choice::Cancel)],
    }
}
