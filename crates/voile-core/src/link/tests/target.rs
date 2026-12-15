use std::path::{Path, PathBuf};

use crate::link::{LinkTarget, is_markdown_path, normalize};

fn base() -> PathBuf {
    Path::new("/notes").join("sub")
}

fn resolve(raw: &str) -> LinkTarget {
    LinkTarget::resolve_with(raw, &base(), |_| false)
}

fn file(path: PathBuf, anchor: Option<&str>) -> LinkTarget {
    LinkTarget::File {
        path,
        anchor: anchor.map(str::to_owned),
    }
}

fn same(anchor: Option<&str>) -> LinkTarget {
    LinkTarget::SameDocument {
        anchor: anchor.map(str::to_owned),
    }
}

#[test]
fn relative_paths_are_joined_to_the_base_dir() {
    assert_eq!(resolve("a.md"), file(base().join("a.md"), None));
    assert_eq!(
        resolve("./deeper/a.md"),
        file(base().join("deeper").join("a.md"), None)
    );
    assert_eq!(
        resolve("../other/b.md"),
        file(Path::new("/notes").join("other").join("b.md"), None)
    );
    assert_eq!(
        resolve("../../../up.md"),
        file(Path::new("/up.md").to_path_buf(), None)
    );
}

#[test]
fn percent_encoded_paths_are_decoded() {
    assert_eq!(
        resolve("my%20notes.md"),
        file(base().join("my notes.md"), None)
    );
    assert_eq!(
        resolve("%E4%B8%AD%E6%96%87.md"),
        file(base().join("中文.md"), None)
    );
    assert_eq!(
        resolve("C%23%20notes.md"),
        file(base().join("C# notes.md"), None)
    );
    assert_eq!(resolve("%e4%b8%ad.md"), file(base().join("中.md"), None));
}

#[test]
fn unencoded_chinese_and_spaces_are_accepted() {
    assert_eq!(
        resolve("我的 筆記.md"),
        file(base().join("我的 筆記.md"), None)
    );
    assert_eq!(
        resolve("  ./書庫/中文.md  "),
        file(base().join("書庫").join("中文.md"), None)
    );
}

#[test]
fn angle_bracket_destinations_are_unwrapped() {
    assert_eq!(
        resolve("<我的 筆記.md#安裝步驟>"),
        file(base().join("我的 筆記.md"), Some("安裝步驟"))
    );
    assert_eq!(resolve("<#表格>"), same(Some("表格")));
}

#[test]
fn malformed_escapes_keep_the_raw_text() {
    assert_eq!(resolve("100%.md"), file(base().join("100%.md"), None));
    assert_eq!(resolve("%zz.md"), file(base().join("%zz.md"), None));
    assert_eq!(resolve("%FF.md"), file(base().join("%FF.md"), None));
    assert_eq!(resolve("a.md#%FF"), file(base().join("a.md"), Some("%FF")));
}

#[test]
fn raw_path_wins_only_when_decoded_path_is_missing() {
    let raw = base().join("a%20b.md");
    let decoded = base().join("a b.md");
    let only_raw = |path: &Path| path == raw;
    assert_eq!(
        LinkTarget::resolve_with("a%20b.md", &base(), only_raw),
        file(raw.clone(), None)
    );
    let both = |path: &Path| path == raw || path == decoded;
    assert_eq!(
        LinkTarget::resolve_with("a%20b.md", &base(), both),
        file(decoded, None)
    );
}

#[test]
fn anchors_are_split_and_decoded() {
    assert_eq!(
        resolve("guide.md#安裝步驟"),
        file(base().join("guide.md"), Some("安裝步驟"))
    );
    assert_eq!(
        resolve("guide.md#%E5%AE%89%E8%A3%9D"),
        file(base().join("guide.md"), Some("安裝"))
    );
    assert_eq!(resolve("guide.md#"), file(base().join("guide.md"), None));
    assert_eq!(
        resolve("guide.md#a#b"),
        file(base().join("guide.md"), Some("a#b"))
    );
}

#[test]
fn fragment_only_links_stay_in_the_same_document() {
    assert_eq!(resolve("#表格"), same(Some("表格")));
    assert_eq!(resolve("#%E8%A1%A8%E6%A0%BC"), same(Some("表格")));
    assert_eq!(resolve("#"), same(None));
    assert_eq!(resolve(""), same(None));
    assert_eq!(resolve("   "), same(None));
}

#[test]
fn web_and_mail_links_are_external_and_kept_verbatim() {
    for raw in [
        "https://example.com/a%20b?q=1#x",
        "HTTP://EXAMPLE.COM",
        "mailto:someone@example.com",
    ] {
        assert_eq!(resolve(raw), LinkTarget::External(raw.to_owned()));
    }
}

#[test]
fn other_schemes_are_unsupported() {
    for raw in [
        "javascript:alert(1)",
        "ftp://example.com/a.md",
        "ms-settings:display",
    ] {
        assert_eq!(resolve(raw), LinkTarget::Unsupported(raw.to_owned()));
    }
}

#[test]
fn file_urls_become_local_paths() {
    assert_eq!(
        resolve("file:///notes/my%20a.md#x"),
        file(Path::new("/notes").join("my a.md"), Some("x"))
    );
    assert_eq!(
        resolve("file://localhost/notes/a.md"),
        file(Path::new("/notes").join("a.md"), None)
    );
}

#[cfg(windows)]
#[test]
fn windows_drive_paths_are_not_schemes() {
    assert_eq!(
        resolve(r"C:\notes\a.md"),
        file(PathBuf::from(r"C:\notes\a.md"), None)
    );
    assert_eq!(
        resolve("C:/notes/a.md"),
        file(PathBuf::from(r"C:\notes\a.md"), None)
    );
    assert_eq!(
        resolve("file:///C:/my%20notes/a.md"),
        file(PathBuf::from(r"C:\my notes\a.md"), None)
    );
}

#[test]
fn normalize_removes_dots_lexically() {
    assert_eq!(
        normalize(Path::new("a/./b/../c.md")),
        Path::new("a").join("c.md")
    );
    assert_eq!(
        normalize(Path::new("../a/../../b.md")),
        Path::new("../../b.md")
    );
    assert_eq!(normalize(Path::new("/a/../../b.md")), Path::new("/b.md"));
}

#[test]
fn markdown_extensions_are_recognized_case_insensitively() {
    for path in ["a.md", "A.MD", "b.markdown", "c.Mkd", "dir/中文.mdown"] {
        assert!(is_markdown_path(Path::new(path)), "{path}");
    }
    for path in ["a.txt", "a.png", "md", "a.md.bak", "資料夾"] {
        assert!(!is_markdown_path(Path::new(path)), "{path}");
    }
}

#[test]
fn rooted_links_point_to_the_library_root_when_given() {
    let root = Path::new("/notes");
    let resolve_in =
        |raw: &str, root: Option<&Path>| LinkTarget::resolve_in_with(raw, &base(), root, |_| false);
    assert_eq!(
        resolve_in("/x.md#a", Some(root)),
        file(root.join("x.md"), Some("a"))
    );
    assert_eq!(
        resolve_in("/deep/y.md", Some(root)),
        file(root.join("deep").join("y.md"), None)
    );
    assert_eq!(
        resolve_in("/x.md", None),
        file(Path::new("/x.md").to_path_buf(), None)
    );
    assert_eq!(
        resolve_in("a.md", Some(root)),
        file(base().join("a.md"), None)
    );
    assert_eq!(
        resolve_in("/x.md", Some(root)),
        resolve_in("\\x.md", Some(root))
    );
}

#[cfg(windows)]
#[test]
fn file_urls_ignore_the_library_root() {
    let target = LinkTarget::resolve_in_with(
        "file:///C:/a.md",
        &base(),
        Some(Path::new(r"D:\lib")),
        |_| false,
    );
    assert_eq!(target, file(PathBuf::from(r"C:\a.md"), None));
}
