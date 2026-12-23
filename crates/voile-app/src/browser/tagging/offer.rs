use std::collections::BTreeMap;

use voile_core::library::tag_key;
use voile_core::tags::{TagList, split_tags};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::browser) struct Offered {
    pub(in crate::browser) name: String,
    pub(in crate::browser) documents: Option<usize>,
    pub(in crate::browser) held: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::browser) struct Offer {
    pub(in crate::browser) typed: Vec<String>,
    pub(in crate::browser) fresh: Vec<String>,
    pub(in crate::browser) rows: Vec<Offered>,
}

impl Offer {
    pub(super) fn new(list: &TagList, kept: &[String], held: &[String], input: &str) -> Self {
        let mut known: BTreeMap<String, Offered> = BTreeMap::new();
        for tag in &list.tags {
            let row = Offered {
                name: tag.name.clone(),
                documents: Some(tag.documents),
                held: false,
            };
            known.insert(tag_key(&tag.name), row);
        }
        for tag in kept.iter().chain(held) {
            known.entry(tag_key(tag)).or_insert_with(|| Offered {
                name: tag.clone(),
                documents: None,
                held: false,
            });
        }
        for tag in held {
            if let Some(row) = known.get_mut(&tag_key(tag)) {
                row.held = true;
            }
        }
        let typed = typed(&known, input);
        let fresh = match typed.as_slice() {
            [only] if known.contains_key(&tag_key(only)) => Vec::new(),
            _ => typed
                .iter()
                .filter(|tag| !known.get(&tag_key(tag)).is_some_and(|row| row.held))
                .cloned()
                .collect(),
        };
        if let [only] = typed.as_slice() {
            let part = tag_key(only);
            known.retain(|key, _| key.contains(&part));
        }
        Self {
            typed,
            fresh,
            rows: known.into_values().collect(),
        }
    }
}

fn typed(known: &BTreeMap<String, Offered>, input: &str) -> Vec<String> {
    let mut seen = Vec::new();
    let mut typed = Vec::new();
    for word in split_tags(input) {
        let key = tag_key(&word);
        if seen.contains(&key) {
            continue;
        }
        typed.push(known.get(&key).map_or(word, |row| row.name.clone()));
        seen.push(key);
    }
    typed
}

#[cfg(test)]
mod tests {
    use voile_core::tags::{Tag, TagList};

    use super::Offer;

    fn offer(input: &str) -> Offer {
        let tag = |name: &str, documents| Tag {
            name: name.to_owned(),
            documents,
        };
        let list = TagList {
            tags: vec![tag("Rust", 3), tag("rust/iced", 1), tag("筆記", 2)],
            problems: Vec::new(),
        };
        let held = ["RUST".to_owned(), "草稿".to_owned()];
        Offer::new(&list, &["剛移除".to_owned()], &held, input)
    }

    fn names(offer: &Offer) -> Vec<&str> {
        offer.rows.iter().map(|row| row.name.as_str()).collect()
    }

    #[test]
    fn every_known_tag_is_offered_once_and_held_ones_are_checked() {
        let offer = offer("");
        assert_eq!(
            names(&offer),
            ["Rust", "rust/iced", "剛移除", "筆記", "草稿"]
        );
        let held: Vec<bool> = offer.rows.iter().map(|row| row.held).collect();
        assert_eq!(held, [true, false, false, false, true]);
        assert_eq!(offer.rows[0].documents, Some(3));
        assert_eq!(offer.rows[4].documents, None);
        assert_eq!(offer.fresh, [""; 0]);
    }

    #[test]
    fn one_word_filters_without_regard_to_case() {
        let part = offer("RUS");
        assert_eq!(names(&part), ["Rust", "rust/iced"]);
        assert_eq!(part.fresh, ["RUS"]);
        let whole = offer("#rUST");
        assert_eq!(names(&whole), ["Rust", "rust/iced"]);
        assert_eq!(whole.typed, ["Rust"]);
        assert_eq!(whole.fresh, [""; 0]);
    }

    #[test]
    fn several_words_do_not_filter_and_list_only_what_would_be_added() {
        let offer = offer("新的，rust 筆記、\"to read\" 新的");
        assert_eq!(offer.rows.len(), 5);
        assert_eq!(offer.typed, ["新的", "Rust", "筆記", "to read"]);
        assert_eq!(offer.fresh, ["新的", "筆記", "to read"]);
    }
}
