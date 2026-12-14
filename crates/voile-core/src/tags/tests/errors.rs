use super::{TagError, add, remove, tags};

fn add_error(source: &str) -> TagError {
    add(source, &tags(&["a"])).unwrap_err()
}

#[test]
fn refuses_a_frontmatter_that_is_not_valid_yaml() {
    let error = add_error("---\ntitle: [沒有關\ntags: [b]\n---\n內文\n");
    assert!(matches!(error, TagError::InvalidYaml { .. }), "{error:?}");
    assert!(error.to_string().contains("不是有效的 YAML"));
    for source in ["---\ntags: [a\n---\n", "---\ntags: [a]\ntags: [b]\n---\n"] {
        let error = remove(source, &tags(&["a"])).unwrap_err();
        assert!(matches!(error, TagError::InvalidYaml { .. }), "{error:?}");
    }
}

#[test]
fn refuses_toml_and_non_mapping_frontmatter() {
    assert!(matches!(
        add_error("+++\ntitle = \"t\"\n+++\n"),
        TagError::Toml
    ));
    assert!(matches!(
        add_error("---\n- a\n- b\n---\n"),
        TagError::NotAMapping
    ));
}

#[test]
fn refuses_tags_it_cannot_rewrite_in_place() {
    for source in [
        "---\ntags: [a,\n  b]\n---\n",
        "---\ntags: {a: 1}\n---\n",
        "---\ntags: [a, [b]]\n---\n",
        "---\ntags: &t [a]\n---\n",
    ] {
        let error = add(source, &tags(&["c"])).unwrap_err();
        assert!(
            matches!(error, TagError::Unsupported { .. }),
            "{source:?}: {error:?}"
        );
        assert!(error.to_string().contains("請直接編輯檔案"));
    }
}

#[test]
fn refuses_empty_or_multiline_tags() {
    assert!(matches!(add("", &[]).unwrap_err(), TagError::NoTags));
    for bad in ["", "  ", "#", "a\nb", "a\tb"] {
        let error = add("", &tags(&[bad])).unwrap_err();
        assert!(
            matches!(error, TagError::InvalidTag { .. }),
            "{bad:?}: {error:?}"
        );
    }
}
