mod allowed;
mod scan;
mod tokens;

#[cfg(test)]
mod tests;

use allowed::{ALLOWED, Allowed, PENDING};
use scan::{Literal, Place, scan};

const APP: &str = "crates/voile-app/src/";
const APP_WORDING: &str = "crates/voile-app/src/i18n/";
const CORE: &str = "crates/voile-core/src/";
const MCP_ONLY: &str = "crates/voile-core/src/amend/";
const SHOWN_CHARS: usize = 30;

pub(super) struct Source {
    pub(super) path: String,
    pub(super) text: String,
}

pub(super) fn check(sources: &[Source]) -> Vec<String> {
    let pending: Vec<&str> = PENDING.iter().copied().flatten().copied().collect();
    violations(sources, &pending, ALLOWED)
}

fn violations(sources: &[Source], pending: &[&str], allowed: &[Allowed]) -> Vec<String> {
    let mut tests = Vec::new();
    let mut found = Vec::new();
    for source in sources
        .iter()
        .filter(|source| source.path.starts_with(APP) || source.path.starts_with(CORE))
        .filter(|source| !source.path.starts_with(MCP_ONLY))
    {
        let scanned = scan(&source.text);
        let folder = module_folder(&source.path);
        tests.extend(
            scanned
                .test_modules
                .iter()
                .map(|name| format!("{folder}{name}")),
        );
        found.extend(
            scanned
                .literals
                .into_iter()
                .filter(|literal| is_hardcoded(&source.path, literal.place))
                .map(|literal| (source.path.as_str(), literal)),
        );
    }
    found.retain(|(path, _)| !tests.iter().any(|module| belongs_to(path, module)));

    let mut unused_pending = pending.to_vec();
    let mut unused_allowed: Vec<&Allowed> = allowed.iter().collect();
    let mut violations = Vec::new();
    for (path, literal) in found {
        if let Some(entry) = allowed
            .iter()
            .find(|entry| entry.path == path && entry.text == literal.text)
        {
            unused_allowed.retain(|other| !std::ptr::eq(*other, entry));
        } else if let Some(entry) = pending.iter().find(|entry| covers(entry, path)) {
            unused_pending.retain(|other| other != entry);
        } else {
            violations.push(describe(path, &literal));
        }
    }
    violations.extend(
        unused_pending
            .iter()
            .map(|entry| format!("{entry}：已經沒有寫死的中文，請從 PENDING 移除")),
    );
    violations.extend(unused_allowed.iter().map(|entry| {
        format!(
            "{}：例外「{}」已經用不到，請從 ALLOWED 移除（{}）",
            entry.path, entry.text, entry.reason
        )
    }));
    violations
}

fn is_hardcoded(path: &str, place: Place) -> bool {
    match place {
        Place::Internal => false,
        Place::ErrorAttribute | Place::Display => path.starts_with(APP) && !is_wording(path),
        Place::Code => !is_wording(path),
    }
}

fn is_wording(path: &str) -> bool {
    path.starts_with(APP_WORDING)
}

fn describe(path: &str, literal: &Literal) -> String {
    let rule = if path.starts_with(APP) {
        "介面文字要寫在 crates/voile-app/src/i18n/"
    } else {
        "給使用者看的文字只能寫在 #[error] 或 Display 裡"
    };
    let words: Vec<&str> = literal.text.split_whitespace().collect();
    let shown: String = words.join(" ").chars().take(SHOWN_CHARS).collect();
    format!("{path}:{}：「{shown}」是寫死的中文，{rule}", literal.line)
}

fn module_folder(path: &str) -> String {
    ["mod.rs", "main.rs", "lib.rs"]
        .iter()
        .find_map(|entry| path.strip_suffix(entry).filter(|dir| dir.ends_with('/')))
        .map_or_else(
            || format!("{}/", path.trim_end_matches(".rs")),
            str::to_owned,
        )
}

fn belongs_to(path: &str, module: &str) -> bool {
    path.strip_prefix(module)
        .is_some_and(|rest| rest == ".rs" || rest.starts_with('/'))
}

fn covers(entry: &str, path: &str) -> bool {
    path == entry || (entry.ends_with('/') && path.starts_with(entry))
}
