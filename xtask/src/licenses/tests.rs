use std::path::{Path, PathBuf};

use serde_json::json;

use super::package::{Package, shipped_packages};
use super::{is_license_name, standard_text};

fn package(license: &str, authors: &[&str]) -> Package {
    Package {
        name: "sample".to_owned(),
        version: "1.0.0".to_owned(),
        license: license.to_owned(),
        repository: String::new(),
        authors: authors.iter().map(|&author| author.to_owned()).collect(),
        dir: PathBuf::new(),
    }
}

#[test]
fn only_normal_dependencies_of_the_shipped_programs_are_listed() {
    let registry = "registry+https://example.test";
    let entry = |name: &str, source: Option<&str>| {
        json!({
            "id": name, "name": name, "version": "1.0.0", "source": source,
            "license": "MIT", "repository": null, "authors": [],
            "manifest_path": format!("/{name}/Cargo.toml"),
        })
    };
    let metadata = json!({
        "packages": [
            entry("voile-app", None),
            entry("xtask", None),
            entry("direct", Some(registry)),
            entry("indirect", Some(registry)),
            entry("for-tests", Some(registry)),
            entry("for-xtask", Some(registry)),
        ],
        "resolve": { "nodes": [
            { "id": "voile-app", "deps": [
                { "pkg": "direct", "dep_kinds": [{ "kind": null }] },
                { "pkg": "for-tests", "dep_kinds": [{ "kind": "dev" }] },
            ]},
            { "id": "xtask", "deps": [{ "pkg": "for-xtask", "dep_kinds": [{ "kind": null }] }] },
            { "id": "direct", "deps": [{ "pkg": "indirect", "dep_kinds": [{ "kind": null }] }] },
        ]},
    });
    let names: Vec<String> = shipped_packages(&metadata)
        .into_iter()
        .map(|package| package.name)
        .collect();
    assert_eq!(names, ["direct", "indirect"]);
}

#[test]
fn license_files_are_recognised_by_name() {
    for name in ["LICENSE", "MIT-LICENSE", "license.md", "COPYING", "NOTICE"] {
        assert!(is_license_name(Path::new(name)), "{name}");
    }
    for name in ["README.md", "Cargo.toml", "license.rs"] {
        assert!(!is_license_name(Path::new(name)), "{name}");
    }
}

#[test]
fn a_package_without_a_license_file_gets_the_standard_text() {
    let text = standard_text(&package("MIT OR Apache-2.0", &["Alice"])).unwrap();
    assert!(text.starts_with("Copyright (c) Alice\n\nPermission is hereby granted"));

    let text = standard_text(&package("Apache-2.0", &[])).unwrap();
    assert!(text.starts_with("Copyright (c) The sample contributors\n"));
}

#[test]
fn an_unknown_license_without_a_file_is_an_error() {
    assert!(standard_text(&package("MPL-2.0", &[])).is_err());
}
