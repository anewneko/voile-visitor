use std::fmt;

use voile_core::language::Language;

use super::{Phrase, language, shown};

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct List<T>(pub(crate) Vec<T>);

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Clauses(pub(crate) Vec<Phrase>);

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Details(pub(crate) Vec<String>);

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Quoted(pub(crate) Vec<String>);

impl<T: fmt::Display> fmt::Display for List<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let separator = match language() {
            Language::TraditionalChinese | Language::Japanese => "、",
            Language::English => ", ",
        };
        joined(f, &self.0, separator)
    }
}

impl fmt::Display for Clauses {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let separator = match language() {
            Language::TraditionalChinese | Language::Japanese => "；",
            Language::English => "; ",
        };
        joined(f, &self.0, separator)
    }
}

impl From<Clauses> for Phrase {
    fn from(clauses: Clauses) -> Self {
        Self::message(clauses)
    }
}

impl fmt::Display for Details {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let separator = match language() {
            Language::TraditionalChinese | Language::Japanese => "　",
            Language::English => " · ",
        };
        joined(f, &self.0, separator)
    }
}

impl fmt::Display for Quoted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (open, close, separator) = match language() {
            Language::TraditionalChinese | Language::Japanese => ("「", "」", ""),
            Language::English => ("\"", "\"", ", "),
        };
        let [open, close] = [open, close].map(|quote| shown(quote.to_owned()));
        let quoted: Vec<String> = self
            .0
            .iter()
            .map(|text| format!("{open}{text}{close}"))
            .collect();
        joined(f, &quoted, separator)
    }
}

fn joined<T: fmt::Display>(
    f: &mut fmt::Formatter<'_>,
    items: &[T],
    separator: &str,
) -> fmt::Result {
    let separator = shown(separator.to_owned());
    for (index, item) in items.iter().enumerate() {
        if index > 0 {
            f.write_str(&separator)?;
        }
        write!(f, "{item}")?;
    }
    Ok(())
}
