use std::fs;

use super::{SearchQuery, Shelf, search};

#[test]
fn archived_documents_are_left_out_unless_asked_for() {
    let shelf = Shelf::new("archived", 1);
    shelf.write(0, "a.md", "---\ntags: [rust]\n---\n共同的詞\n");
    shelf.write(
        0,
        "b.md",
        "---\ntags: [rust]\narchived: true\n---\n共同的詞\n",
    );
    shelf.write(0, "c.md", "---\narchived: false\n---\n共同的詞\n");
    shelf.scan();
    assert_eq!(shelf.found_sorted("共同"), ["a.md", "c.md"]);
    let with_archived = |text: &str, tags: &[&str]| {
        let query = SearchQuery {
            tags: tags.iter().map(|tag| (*tag).to_owned()).collect(),
            include_archived: true,
            ..SearchQuery::new(text)
        };
        let results = search(&shelf.registry, &query, 50);
        let mut found: Vec<(String, bool)> = results
            .hits
            .into_iter()
            .map(|hit| (hit.document.relative, hit.document.archived))
            .collect();
        found.sort();
        found
    };
    assert_eq!(
        with_archived("共同", &[]),
        [
            ("a.md".to_owned(), false),
            ("b.md".to_owned(), true),
            ("c.md".to_owned(), false)
        ]
    );
    assert_eq!(with_archived("", &["rust"]).len(), 2);
    let tagged = SearchQuery {
        tags: vec!["rust".to_owned()],
        ..SearchQuery::new("")
    };
    assert_eq!(search(&shelf.registry, &tagged, 50).total, 1);
}

#[test]
fn archiving_outside_the_app_is_followed() {
    let shelf = Shelf::new("archived-sync", 1);
    let path = shelf.write(0, "a.md", "---\ntitle: 甲\n---\n共同的詞\n");
    let mut library = shelf.open(0);
    library.scan(|_| {}).unwrap();
    assert_eq!(shelf.found("共同"), ["a.md"]);
    fs::write(&path, "---\ntitle: 甲\narchived: true\n---\n共同的詞\n").unwrap();
    library.apply(std::slice::from_ref(&path)).unwrap();
    assert_eq!(shelf.found("共同").len(), 0);
    assert!(library.document(&path).unwrap().unwrap().archived);
    fs::write(&path, "---\ntitle: 甲\n---\n共同的詞，取消歸檔\n").unwrap();
    library.apply(std::slice::from_ref(&path)).unwrap();
    assert_eq!(shelf.found("共同"), ["a.md"]);
}
