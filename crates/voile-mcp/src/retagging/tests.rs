use std::fs;
use std::sync::mpsc;
use std::time::Duration;

use voile_core::draft::ContentHash;
use voile_core::library::{Library, Registry};
use voile_core::watch::{self, Depth, Reaction, Watcher};

use super::{Change, TagParams, retag};
use crate::fixture::{Fixture, write_under};
use crate::tagging::{ListTagsParams, list_tags};

fn params(path: &str, tags: &[&str]) -> TagParams {
    TagParams {
        path: path.to_owned(),
        library: None,
        tags: tags.iter().map(|tag| (*tag).to_owned()).collect(),
    }
}

#[test]
fn adds_tags_and_updates_the_index() {
    let fixture = Fixture::new("tag-add");
    let path = fixture.write("子/書.md", "# 書\r\n\r\n內文\r\n");
    let result = retag(
        fixture.options(),
        &params("子/書.md", &["魔法", "#書庫"]),
        Change::Add,
    )
    .unwrap();
    assert!(result.written);
    assert_eq!(result.changed, ["魔法", "書庫"]);
    assert_eq!(result.book.path, path);
    assert_eq!(result.book.tags, ["魔法", "書庫"]);
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "---\r\ntags: [魔法, 書庫]\r\n---\r\n# 書\r\n\r\n內文\r\n"
    );
    let listed = list_tags(fixture.options(), &ListTagsParams::default()).unwrap();
    assert_eq!(listed.tags.len(), 2);
}

#[test]
fn removes_tags_and_reports_the_ones_that_were_not_there() {
    let fixture = Fixture::new("tag-remove");
    let path = fixture.write("書.md", "---\ntags:\n  - a\n  - b\n---\n");
    let absolute = path.display().to_string();
    let result = retag(
        fixture.options(),
        &params(&absolute, &["a", "c"]),
        Change::Remove,
    )
    .unwrap();
    assert_eq!(result.changed, ["a"]);
    assert_eq!(result.unchanged, ["c"]);
    assert_eq!(result.book.tags, ["b"]);
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "---\ntags:\n  - b\n---\n"
    );
    let again = retag(
        fixture.options(),
        &params(&absolute, &["a"]),
        Change::Remove,
    )
    .unwrap();
    assert!(!again.written);
    assert_eq!(again.book.tags, ["b"]);
}

#[test]
fn refuses_files_the_library_does_not_hold() {
    let fixture = Fixture::new("tag-outside");
    let outside = write_under(fixture.config(), "外.md", "外\n");
    let text = fixture.write("筆記.txt", "文字\n");
    let hidden = fixture.write(".隱藏/書.md", "隱藏\n");
    for path in [&outside, &text, &hidden] {
        let wanted = params(&path.display().to_string(), &["a"]);
        assert!(retag(fixture.options(), &wanted, Change::Add).is_err());
    }
    assert_eq!(fs::read_to_string(&outside).unwrap(), "外\n");
    assert_eq!(fs::read_to_string(&text).unwrap(), "文字\n");
    assert_eq!(fs::read_to_string(&hidden).unwrap(), "隱藏\n");
}

#[test]
fn explains_why_a_frontmatter_cannot_be_changed() {
    let fixture = Fixture::new("tag-invalid");
    let text = "---\ntitle: [壞\n---\n";
    let path = fixture.write("書.md", text);
    let error = retag(fixture.options(), &params("書.md", &["a"]), Change::Add).unwrap_err();
    assert!(error.contains("不是有效的 YAML"), "{error}");
    assert!(error.contains("書.md"), "{error}");
    let empty = retag(fixture.options(), &params("書.md", &[]), Change::Add).unwrap_err();
    assert!(empty.contains("沒有指定標籤"), "{empty}");
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
}

#[test]
fn another_program_holding_the_index_sees_the_new_tags() {
    let fixture = Fixture::new("tag-shared");
    let path = fixture.write("書.md", "內文\n");
    let registry = Registry::load(fixture.config()).unwrap();
    let entry = &registry.entries()[0];
    let mut held = Library::open(entry, &registry.index_file(entry)).unwrap();
    held.scan(|_| {}).unwrap();
    retag(fixture.options(), &params("書.md", &["a"]), Change::Add).unwrap();
    let seen = held.document(&path).unwrap().unwrap();
    assert_eq!(seen.tags, ["a"]);
}

#[test]
fn an_open_tab_is_told_to_reload_or_ask() {
    let fixture = Fixture::new("tag-watch");
    let original = "# 書\n";
    let path = fixture.write("書.md", original);
    let (sender, receiver) = mpsc::channel();
    let _watcher = Watcher::with_delay(
        fixture.books(),
        Depth::Shallow,
        Duration::from_millis(50),
        move |changed| {
            let _ = sender.send(changed);
        },
    )
    .unwrap();
    retag(fixture.options(), &params("書.md", &["a"]), Change::Add).unwrap();
    let changed = receiver.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(
        changed
            .iter()
            .any(|changed| watch::concerns(changed, &path))
    );
    let base = ContentHash::of(original);
    let Reaction::Reload(text) = watch::react(&path, base, false).unwrap() else {
        panic!("沒有未存變更時應重新載入");
    };
    assert_eq!(text, "---\ntags: [a]\n---\n# 書\n");
    assert_eq!(watch::react(&path, base, true).unwrap(), Reaction::Conflict);
}

#[test]
fn untagging_a_book_without_frontmatter_restores_its_text() {
    let fixture = Fixture::new("tag-round-trip");
    let original = "# 書\n";
    let path = fixture.write("書.md", original);
    retag(fixture.options(), &params("書.md", &["a"]), Change::Add).unwrap();
    let result = retag(fixture.options(), &params("書.md", &["a"]), Change::Remove).unwrap();
    assert!(result.written);
    assert_eq!(result.book.tags, Vec::<String>::new());
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
}
