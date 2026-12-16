use super::{SearchQuery, Shelf, search};
use crate::library::Scope;
use crate::tags::{Tag, list_tags};

fn tag(name: &str, documents: usize) -> Tag {
    Tag {
        name: name.to_owned(),
        documents,
    }
}

#[test]
fn tag_filters_ignore_case_and_include_children() {
    let shelf = Shelf::new("tag-rules", 1);
    shelf.write(0, "a.md", "---\ntags: [Rust]\n---\n甲\n");
    shelf.write(0, "b.md", "---\ntags: [rust/async]\n---\n乙\n");
    shelf.write(0, "c.md", "---\ntags: [rustacean, 100%_done]\n---\n丙\n");
    shelf.scan();
    let found = |tags: &[&str]| {
        let query = SearchQuery {
            tags: tags.iter().map(|tag| (*tag).to_owned()).collect(),
            ..SearchQuery::new("")
        };
        let mut found: Vec<String> = search(&shelf.registry, &query, 50)
            .hits
            .into_iter()
            .map(|hit| hit.document.relative)
            .collect();
        found.sort();
        found
    };
    assert_eq!(found(&["rust"]), ["a.md", "b.md"]);
    assert_eq!(found(&["RUST/Async"]), ["b.md"]);
    assert_eq!(found(&["100%_DONE"]), ["c.md"]);
    assert_eq!(found(&["100"]), Vec::<String>::new());
}

#[test]
fn the_tag_list_counts_children_and_prefers_the_common_spelling() {
    let shelf = Shelf::new("tag-list", 2);
    shelf.write(0, "a.md", "---\ntags: [Rust, 筆記]\n---\n");
    shelf.write(0, "b.md", "---\ntags: [rust]\n---\n");
    shelf.write(1, "c.md", "---\ntags: [rust/async, 專案/甲]\n---\n");
    shelf.write(1, "d.md", "---\ntags: [rust]\narchived: true\n---\n");
    shelf.scan();
    let listed = list_tags(&shelf.registry, &Scope::All, false);
    assert_eq!(listed.problems, Vec::new());
    assert_eq!(
        listed.tags,
        [
            tag("Rust", 3),
            tag("rust/async", 1),
            tag("專案", 1),
            tag("專案/甲", 1),
            tag("筆記", 1),
        ]
    );
    let with_archived = list_tags(&shelf.registry, &Scope::All, true);
    assert_eq!(with_archived.tags[0], tag("rust", 4));
    let one = list_tags(
        &shelf.registry,
        &Scope::One(shelf.entry(0).id().clone()),
        false,
    );
    assert_eq!(one.tags, [tag("Rust", 2), tag("筆記", 1)]);
}
