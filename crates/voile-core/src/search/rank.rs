use super::find::{contains, occurrences};
use crate::document::SourceRange;
use crate::library::Candidate;
use crate::privacy;

const TITLE_WEIGHT: f64 = 2.0;
const NAME_WEIGHT: f64 = 1.5;
const LENGTH_UNIT: f64 = 2048.0;
const LENGTH_WEIGHT: f64 = 0.15;

pub(crate) struct Scored {
    pub(crate) candidate: Candidate,
    pub(crate) score: f64,
    pub(crate) matches: usize,
    pub(crate) first: Option<SourceRange>,
}

pub(crate) fn score(candidate: Candidate, terms: &[String]) -> Option<Scored> {
    let body = candidate.body.as_str();
    let title = candidate.document.display_title();
    let name = candidate
        .document
        .relative
        .rsplit('/')
        .next()
        .unwrap_or_default();
    let mut total = 0.0;
    let mut matches = 0;
    let mut first: Option<SourceRange> = None;
    for term in terms {
        let mut count = 0usize;
        for start in occurrences(body, term) {
            count += 1;
            if first.is_none_or(|known| start < known.start) {
                first = Some(SourceRange::new(start, start + term.len()));
            }
        }
        if count == 0 && !contains(&candidate.document.relative, term) {
            return None;
        }
        matches += count;
        total += ln_1p(count);
        if contains(&title, term) {
            total += TITLE_WEIGHT;
        }
        if contains(name, term) {
            total += NAME_WEIGHT;
        }
    }
    let length = 1.0 + LENGTH_WEIGHT * ln_1p_f(body_len(body) / LENGTH_UNIT);
    Some(Scored {
        candidate,
        score: total / length,
        matches,
        first,
    })
}

fn ln_1p(count: usize) -> f64 {
    ln_1p_f(f64::from(u32::try_from(count).unwrap_or(u32::MAX)))
}

fn ln_1p_f(value: f64) -> f64 {
    value.ln_1p()
}

fn body_len(body: &str) -> f64 {
    f64::from(u32::try_from(body.len()).unwrap_or(u32::MAX))
}

pub(crate) fn conceal(mut candidate: Candidate) -> Candidate {
    if let std::borrow::Cow::Owned(body) = privacy::redact(&candidate.body) {
        candidate.body = body;
    }
    candidate.document.title = candidate
        .document
        .title
        .map(|title| privacy::redact_plain(&title).into_owned());
    candidate
}
