use std::fs;

use super::TempDir;
use crate::library::{Access, LibraryEntry, LibraryError, Registry};

fn list(config: &TempDir) -> String {
    fs::read_to_string(config.path().join("libraries.json")).unwrap()
}

fn root(dir: &TempDir) -> String {
    serde_json::to_string(dir.path()).unwrap()
}

fn two(name: &str) -> (TempDir, [TempDir; 2], Registry, [LibraryEntry; 2]) {
    let config = TempDir::new(name);
    let dirs = [
        TempDir::new(&format!("{name}-a")),
        TempDir::new(&format!("{name}-b")),
    ];
    let mut registry = Registry::load(config.path()).unwrap();
    let entries = [0, 1].map(|index: usize| registry.add(dirs[index].path()).unwrap());
    (config, dirs, registry, entries)
}

#[test]
fn stricter_access_sorts_first() {
    assert!(Access::Hidden < Access::ReadOnly && Access::ReadOnly < Access::Editable);
    assert_eq!(Access::default(), Access::Editable);
    let writable = Access::ALL.map(Access::allows_writing);
    assert_eq!(writable, [false, false, true]);
}

#[test]
fn a_new_library_is_editable_and_keeps_the_original_format() {
    let (config, _dirs, registry, [a, b]) = two("access-default");
    assert_eq!(registry.access(&a), Access::Editable);
    assert_eq!(registry.access(&b), Access::Editable);
    let text = list(&config);
    assert!(text.contains("\"version\": 1"), "{text}");
    assert!(!text.contains("\"access\""), "{text}");
}

#[test]
fn a_restriction_survives_a_reload_and_is_refused_by_older_versions() {
    let (config, _dirs, mut registry, [a, b]) = two("access-set");
    let changed = registry.set_access(a.id(), Access::ReadOnly).unwrap();
    assert_eq!(changed.as_ref(), Some(&a));
    let text = list(&config);
    assert!(text.contains("\"version\": 2"), "{text}");
    let loaded = Registry::load(config.path()).unwrap();
    assert_eq!(loaded.access(&a), Access::ReadOnly);
    assert_eq!(loaded.access(&b), Access::Editable);
    assert_eq!(loaded.entries(), registry.entries());
    registry.set_access(a.id(), Access::Editable).unwrap();
    let text = list(&config);
    assert!(text.contains("\"version\": 1"), "{text}");
    assert!(!text.contains("\"access\""), "{text}");
}

#[test]
fn other_changes_keep_the_restrictions() {
    let (config, _dirs, mut registry, [a, b]) = two("access-keep");
    let more = TempDir::new("access-keep-c");
    registry.set_access(a.id(), Access::Hidden).unwrap();
    let c = registry.add(more.path()).unwrap();
    registry.remove(b.id()).unwrap();
    let loaded = Registry::load(config.path()).unwrap();
    assert_eq!(loaded.access(&a), Access::Hidden);
    assert_eq!(loaded.access(&c), Access::Editable);
    registry.remove(a.id()).unwrap();
    assert!(list(&config).contains("\"version\": 1"));
    let again = registry.add(a.root()).unwrap();
    assert_eq!(registry.access(&again), Access::Editable);
}

#[test]
fn setting_access_keeps_changes_by_another_program() {
    let (config, _dirs, mut gui, [a, b]) = two("access-shared");
    let mut other = Registry::load(config.path()).unwrap();
    other.remove(b.id()).unwrap();
    gui.set_access(a.id(), Access::ReadOnly).unwrap();
    assert_eq!(gui.entries(), std::slice::from_ref(&a));
    assert_eq!(gui.set_access(b.id(), Access::Hidden).unwrap(), None);
    let loaded = Registry::load(config.path()).unwrap();
    assert_eq!(loaded.entries(), [a]);
}

#[cfg(windows)]
#[test]
fn a_failed_write_keeps_the_previous_access() {
    use std::os::windows::fs::OpenOptionsExt;
    const SHARE_READ: u32 = 1;
    let (config, _dirs, mut registry, [a, _]) = two("access-failed");
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(SHARE_READ)
        .open(config.path().join("libraries.json"))
        .unwrap();
    assert!(registry.set_access(a.id(), Access::Hidden).is_err());
    assert_eq!(registry.access(&a), Access::Editable);
    drop(held);
    assert_eq!(
        Registry::load(config.path()).unwrap().access(&a),
        Access::Editable
    );
}

#[test]
fn hidden_libraries_are_left_out_of_the_visible_ones() {
    let (_config, dirs, mut registry, [a, b]) = two("access-visible");
    registry.set_access(a.id(), Access::Hidden).unwrap();
    registry.set_access(b.id(), Access::ReadOnly).unwrap();
    let visible = registry.visible();
    assert_eq!(visible.entries(), std::slice::from_ref(&b));
    assert_eq!(visible.access(&b), Access::ReadOnly);
    assert_eq!(visible.library_of(&dirs[0].path().join("a.md")), None);
    assert_eq!(visible.get(a.id()), None);
}

#[test]
fn a_handwritten_list_without_access_is_editable() {
    let config = TempDir::new("access-handwritten");
    let books = TempDir::new("access-handwritten-books");
    let text = format!(
        r#"{{"version":1,"note":"手寫","libraries":[{{"root":{},"memo":"x"}}]}}"#,
        root(&books)
    );
    config.write("libraries.json", &text);
    let registry = Registry::load(config.path()).unwrap();
    assert_eq!(registry.entries().len(), 1);
    assert_eq!(registry.access(&registry.entries()[0]), Access::Editable);
}

#[test]
fn a_restriction_written_into_an_old_list_still_counts() {
    let config = TempDir::new("access-old");
    let books = TempDir::new("access-old-books");
    let text = format!(
        r#"{{"version":1,"libraries":[{{"root":{},"access":"hidden"}}]}}"#,
        root(&books)
    );
    config.write("libraries.json", &text);
    let registry = Registry::load(config.path()).unwrap();
    assert_eq!(registry.access(&registry.entries()[0]), Access::Hidden);
}

#[test]
fn unreadable_access_makes_the_whole_list_an_error() {
    let config = TempDir::new("access-unknown");
    let books = TempDir::new("access-unknown-books");
    let root = root(&books);
    for (version, field) in [
        (2, r#","access":"readonly""#),
        (2, r#","access":"Hidden""#),
        (2, r#","access":null"#),
        (2, r#","acess":"hidden""#),
        (2, ""),
        (1, r#","access":"none""#),
        (1, r#","access":null"#),
        (1, r#","access":1"#),
    ] {
        let text = format!(r#"{{"version":{version},"libraries":[{{"root":{root}{field}}}]}}"#);
        config.write("libraries.json", &text);
        assert!(
            matches!(
                Registry::load(config.path()),
                Err(LibraryError::CorruptRegistry { .. })
            ),
            "{text}"
        );
    }
}

#[test]
fn repeated_or_nested_handwritten_roots_take_the_strictest_access() {
    let config = TempDir::new("access-nested");
    let books = TempDir::new("access-nested-books");
    let inner = serde_json::to_string(&books.path().join("inner")).unwrap();
    let root = root(&books);
    let nested = format!(
        r#"{{"version":2,"libraries":[{{"root":{root},"access":"editable"}},
        {{"root":{inner},"access":"hidden"}}]}}"#
    );
    config.write("libraries.json", &nested);
    let registry = Registry::load(config.path()).unwrap();
    assert_eq!(registry.access(&registry.entries()[0]), Access::Hidden);
    assert_eq!(registry.visible().entries(), []);
    let repeated = format!(
        r#"{{"version":2,"libraries":[{{"root":{root},"access":"read-only"}},
        {{"root":{root},"access":"editable"}}]}}"#
    );
    config.write("libraries.json", &repeated);
    let mut registry = Registry::load(config.path()).unwrap();
    let entry = registry.entries()[1].clone();
    assert_eq!(registry.access(&entry), Access::ReadOnly);
    registry.remove(entry.id()).unwrap();
    assert_eq!(registry.access(&entry), Access::ReadOnly);
}

#[cfg(windows)]
#[test]
fn paths_through_a_junction_are_recognised() {
    let (_config, dirs, _registry, [a, _]) = two("access-junction");
    let link = dirs[0].path().join("捷徑");
    assert!(
        std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .args([&link, dirs[1].path()])
            .output()
            .unwrap()
            .status
            .success()
    );
    dirs[1].write("x.md", "外面\n");
    dirs[0].write("子/y.md", "裡面\n");
    assert!(a.crosses_link(&link.join("x.md")));
    assert!(a.crosses_link(&link.join("沒有.md")));
    assert!(!a.crosses_link(&dirs[0].path().join("子").join("y.md")));
    assert!(!a.crosses_link(&dirs[0].path().join("沒有").join("y.md")));
    assert!(!a.crosses_link(&dirs[1].path().join("x.md")));
    fs::remove_dir(&link).unwrap();
}
