use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use voile_core::library::{Access, LibraryEntry, Registry};

use crate::creating::{CreateParams, create_book};
use crate::editing::{EditParams, InsertParams, edit_book, insert_section};
use crate::fixture::{Fixture, write_under};
use crate::listing::{CatalogParams, catalog};
use crate::options::Options;
use crate::organizing::{MoveParams, move_book, set_archived};
use crate::reading::{ReadParams, read_book};
use crate::retagging::{Change, TagParams, retag};
use crate::searching::{SeekParams, seek};
use crate::tagging::{ListTagsParams, list_tags};
use crate::versions::Versions;

const TEXT: &str = "\u{feff}---\r\ntags: [機密, 共同]\r\n---\r\n# 標題\r\n\r\n內文，沒有結尾換行";

fn shown<T: Serialize>(result: Result<T, String>) -> String {
    match result {
        Ok(value) => serde_json::to_string_pretty(&value).unwrap(),
        Err(error) => format!("錯誤：{error}"),
    }
}

fn edits(options: &Options, path: &str, library: Option<&str>) -> Vec<String> {
    let versions = Versions::default();
    let library = library.map(str::to_owned);
    let version = || {
        let params = ReadParams {
            path: path.to_owned(),
            library: library.clone(),
        };
        read_book(options, &params)
            .map_or_default(|read| versions.issue(&read.book.path, read.stamp))
    };
    let editing = EditParams {
        path: path.to_owned(),
        library: library.clone(),
        old_text: "標題".to_owned(),
        new_text: "標題".repeat(2),
        version: version(),
    };
    let edited = shown(edit_book(options, &versions, &editing));
    let inserting = InsertParams {
        path: path.to_owned(),
        library: library.clone(),
        section: "標題標題".to_owned(),
        text: "加入".to_owned(),
        version: version(),
    };
    let mut answers = vec![
        edited,
        shown(insert_section(options, &versions, &inserting)),
    ];
    if let Some(library) = library {
        let creating = CreateParams {
            library,
            relative: Path::new(path)
                .with_file_name("新.md")
                .display()
                .to_string(),
            content: "新\n".to_owned(),
        };
        answers.push(shown(create_book(options, &versions, &creating)));
    }
    answers
}

fn writes(options: &Options, path: &str, library: Option<&str>, to: &str) -> Vec<String> {
    let edited = edits(options, path, library);
    let library = library.map(str::to_owned);
    let path = path.to_owned();
    let tagging = |tag: &str| TagParams {
        path: path.clone(),
        library: library.clone(),
        tags: vec![tag.to_owned()],
    };
    let book = ReadParams {
        path: path.clone(),
        library: library.clone(),
    };
    let moving = MoveParams {
        path: path.clone(),
        library: library.clone(),
        to: to.to_owned(),
    };
    let mut answers = edited;
    answers.extend([
        shown(retag(options, &tagging("新"), Change::Add)),
        shown(retag(options, &tagging("共同"), Change::Add)),
        shown(retag(options, &tagging("共同"), Change::Remove)),
        shown(set_archived(options, &book, true)),
        shown(set_archived(options, &book, false)),
        shown(move_book(options, &moving)),
    ]);
    answers
}

fn read(options: &Options, path: &str, library: Option<&str>) -> String {
    let params = ReadParams {
        path: path.to_owned(),
        library: library.map(str::to_owned),
    };
    shown(read_book(options, &params).map(|read| (read.book, read.content)))
}

fn lists(options: &Options, library: Option<&str>) -> Vec<String> {
    let library = library.map(str::to_owned);
    let mut found = vec![
        shown(catalog(
            options,
            &CatalogParams {
                library: library.clone(),
                include_archived: true,
                ..CatalogParams::default()
            },
        )),
        shown(catalog(
            options,
            &CatalogParams {
                library: library.clone(),
                tags: vec!["共同".to_owned()],
                ..CatalogParams::default()
            },
        )),
        shown(list_tags(
            options,
            &ListTagsParams {
                library: library.clone(),
                include_archived: true,
            },
        )),
    ];
    for (query, tags) in [("內文", vec![]), ("", vec!["機密".to_owned()])] {
        found.push(shown(seek(
            options,
            &SeekParams {
                query: query.to_owned(),
                library: library.clone(),
                tags,
                ..SeekParams::default()
            },
        )));
    }
    found
}

fn every_answer(options: &Options, target: &LibraryEntry) -> Vec<String> {
    let root = target.root().display().to_string();
    let absolute = target.root().join("子").join("書.md").display().to_string();
    let missing = target.root().join("沒有.md").display().to_string();
    let name = target.name();
    let mut answers = lists(options, None);
    for library in [&name, &name.to_uppercase(), &root, target.id().as_str()] {
        answers.extend(lists(options, Some(library)));
        answers.push(read(options, "子/書.md", Some(library)));
        answers.extend(writes(options, "子/書.md", Some(library), "搬走.md"));
    }
    for path in [&absolute, &absolute.to_uppercase(), &missing, &root] {
        answers.push(read(options, path, None));
        answers.extend(writes(options, path, None, "搬走.md"));
    }
    for path in ["子/書.md", "同名.md"] {
        answers.push(read(options, path, None));
    }
    answers.extend(writes(options, "子/書.md", None, "搬走.md"));
    for to in [&absolute, &missing] {
        let moving = MoveParams {
            path: "目錄.md".to_owned(),
            library: None,
            to: to.clone(),
        };
        answers.push(shown(move_book(options, &moving)));
    }
    answers
}

fn files_under(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.push((path.clone(), Vec::new()));
            found.extend(files_under(&path));
        } else {
            found.push((path.clone(), fs::read(&path).unwrap()));
        }
    }
    found.sort();
    found
}

fn with_target(name: &str) -> (Fixture, LibraryEntry) {
    let mut fixture = Fixture::new(name);
    fixture.write("目錄.md", "---\ntags: [共同]\n---\n公開的內文\n");
    fixture.write("同名.md", "# 標題\n\n公開\n");
    fixture.write("子/說明.md", "公開\n");
    let target = fixture.add_library(&format!("{name}-target"), "target");
    write_under(target.root(), "子/書.md", TEXT);
    write_under(target.root(), "同名.md", "另一份\n");
    write_under(target.root(), "引用.md", "[書](子/書.md)\n");
    (fixture, target)
}

#[test]
fn a_hidden_library_answers_exactly_like_one_that_is_not_registered() {
    let (fixture, target) = with_target("hidden");
    let before = files_under(target.root());
    fixture.restrict(target.id(), Access::Hidden);
    let hidden = every_answer(fixture.options(), &target);
    let hidden_read_only = every_answer(&fixture.read_only(), &target);
    Registry::load(fixture.config())
        .unwrap()
        .remove(target.id())
        .unwrap()
        .unwrap();
    assert_eq!(hidden, every_answer(fixture.options(), &target));
    assert_eq!(
        hidden_read_only,
        every_answer(&fixture.read_only(), &target)
    );
    assert_eq!(files_under(target.root()), before);
    let listed = lists(fixture.options(), None).join("\n");
    assert!(
        !listed.contains("target") && !listed.contains("機密"),
        "{listed}"
    );
}

#[test]
fn hiding_every_library_answers_like_having_none() {
    let fixture = Fixture::new("hidden-all");
    let target = Registry::load(fixture.config()).unwrap().entries()[0].clone();
    fixture.write("子/書.md", TEXT);
    fixture.restrict(target.id(), Access::Hidden);
    let hidden = every_answer(fixture.options(), &target);
    let empty = Fixture::empty("hidden-none");
    assert_eq!(hidden, every_answer(empty.options(), &target));
    assert!(
        hidden
            .iter()
            .all(|answer| answer.contains("還沒有新增任何書庫"))
    );
}

#[test]
fn a_read_only_library_can_be_read_but_never_written() {
    let (fixture, target) = with_target("read-only");
    let absolute = target.root().join("子").join("書.md").display().to_string();
    fixture.restrict(target.id(), Access::ReadOnly);
    let before = files_under(target.root());
    assert!(read(fixture.options(), "子/書.md", Some("target")).contains("沒有結尾換行"));
    assert!(lists(fixture.options(), Some("target"))[4].contains("書.md"));
    let mut refused = writes(fixture.options(), &absolute, None, "搬走.md");
    refused.extend(writes(
        fixture.options(),
        "子/書.md",
        Some("target"),
        "搬走.md",
    ));
    refused.extend(writes(fixture.options(), "子/書.md", None, "搬走.md"));
    for answer in &refused {
        assert!(answer.contains("「target」設為唯讀"), "{answer}");
        assert!(answer.contains("「⋯」→「書庫」"), "{answer}");
    }
    assert_eq!(files_under(target.root()), before);
    let allowed = writes(fixture.options(), "同名.md", Some("books"), "改名.md");
    assert!(
        allowed.iter().all(|answer| !answer.starts_with("錯誤")),
        "{allowed:?}"
    );
}

#[test]
fn the_read_only_option_covers_editable_libraries() {
    let (fixture, target) = with_target("option");
    let options = fixture.read_only();
    let before = [files_under(target.root()), files_under(fixture.books())];
    assert!(read(&options, "子/書.md", None).contains("沒有結尾換行"));
    for access in [Access::Editable, Access::ReadOnly] {
        fixture.restrict(target.id(), access);
        for answer in writes(&options, "子/書.md", Some("target"), "搬走.md") {
            assert!(answer.contains("--read-only"), "{answer}");
        }
    }
    for answer in writes(&options, "目錄.md", None, "搬走.md") {
        assert!(answer.contains("--read-only"), "{answer}");
    }
    assert_eq!(
        [files_under(target.root()), files_under(fixture.books())],
        before
    );
}

#[cfg(windows)]
#[test]
fn a_junction_does_not_lead_into_a_restricted_library() {
    let (fixture, target) = with_target("junction");
    fixture.restrict(target.id(), Access::Hidden);
    let link = fixture.books().join("捷徑");
    let made = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .args([&link, target.root()])
        .output()
        .unwrap();
    assert!(made.status.success());
    let before = files_under(target.root());
    let through = |relative: &str| {
        let mut answers = vec![read(fixture.options(), relative, Some("books"))];
        answers.extend(writes(
            fixture.options(),
            relative,
            Some("books"),
            "搬走.md",
        ));
        let moving = MoveParams {
            path: "目錄.md".to_owned(),
            library: None,
            to: relative.to_owned(),
        };
        answers.push(shown(move_book(fixture.options(), &moving)));
        answers
    };
    let existing = through("捷徑/同名.md");
    assert!(
        existing.iter().all(|answer| answer.contains("經過捷徑")),
        "{existing:?}"
    );
    let missing: Vec<String> = through("捷徑/沒有.md")
        .into_iter()
        .map(|answer| answer.replace("沒有.md", "同名.md"))
        .collect();
    assert_eq!(existing, missing);
    assert_eq!(files_under(target.root()), before);
    fs::remove_dir(&link).unwrap();
}
