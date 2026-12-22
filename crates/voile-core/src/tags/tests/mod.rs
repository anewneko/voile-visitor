mod archive;
mod case;
mod empty;
mod errors;
mod file;
mod inline;
mod input;
mod list;

use super::{Retagged, TagError, add, remove};
use crate::library::Metadata;

fn tags(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn added(source: &str, names: &[&str]) -> String {
    rewritten(add(source, &tags(names)))
}

fn removed(source: &str, names: &[&str]) -> String {
    rewritten(remove(source, &tags(names)))
}

fn rewritten(result: Result<Retagged, TagError>) -> String {
    let retagged = result.unwrap();
    let text = retagged.text.unwrap();
    assert_eq!(Metadata::parse(&text).tags, retagged.tags);
    text
}
