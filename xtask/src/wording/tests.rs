use super::allowed::Allowed;
use super::scan::{Place, scan};
use super::{Source, violations};

fn source(path: &str, text: &str) -> Source {
    Source {
        path: path.to_owned(),
        text: text.to_owned(),
    }
}

fn places(text: &str) -> Vec<(String, Place)> {
    scan(text)
        .literals
        .into_iter()
        .map(|literal| (literal.text, literal.place))
        .collect()
}

#[test]
fn hardcoded_text_is_reported_with_its_line() {
    let app = source(
        "crates/voile-app/src/browser/a.rs",
        "/// 說明\nfn f() {\n    text(\"關閉\");\n    text(\"ok\");\n    split('、');\n}\n",
    );
    let found = violations(&[app], &[]);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[0].contains("a.rs:3：「關閉」"), "{}", found[0]);
    assert!(found[1].contains("a.rs:5：「、」"), "{}", found[1]);
}

#[test]
fn raw_and_multiline_texts_are_read_whole() {
    let text = "let a = r#\"甲\"乙\"#;\nlet b = \"丙\\\"\n丁\";\nlet c = b\"x\";\nlet d = '\\'';";
    assert_eq!(
        places(text),
        [
            ("甲\"乙".to_owned(), Place::Code),
            ("丙\\\"\n丁".to_owned(), Place::Code),
        ]
    );
}

#[test]
fn the_wording_folder_and_other_crates_may_hold_text() {
    let sources = [
        source("crates/voile-app/src/i18n/a.rs", "\"關閉\""),
        source("crates/voile-mcp/src/a.rs", "\"關閉\""),
        source("xtask/src/a.rs", "\"關閉\""),
    ];
    assert_eq!(violations(&sources, &[]), Vec::<String>::new());
}

#[test]
fn expectations_and_lint_reasons_are_not_interface_text() {
    let text = "#[expect(lint, reason = \"原因\")]\nfn f() { x.expect(\"不會失敗\"); }";
    let app = source("crates/voile-app/src/a.rs", text);
    assert_eq!(violations(&[app], &[]), Vec::<String>::new());
    let label = source("crates/voile-app/src/a.rs", "fn f() { expect(\"關閉\"); }");
    assert_eq!(violations(&[label], &[]).len(), 1);
}

#[test]
fn core_text_belongs_to_errors_and_display() {
    let text = concat!(
        "enum E { #[error(\"甲：{0}\", x.display())] A }\n",
        "impl fmt::Display for E { fn fmt() { write!(f, \"乙\") } }\n",
        "impl E { fn label() { \"丙\" } }\n",
    );
    let found = violations(&[source("crates/voile-core/src/a.rs", text)], &[]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("丙"), "{}", found[0]);
    let in_app = violations(&[source("crates/voile-app/src/a.rs", text)], &[]);
    assert_eq!(in_app.len(), 3, "{in_app:?}");
}

#[test]
fn core_translations_belong_to_the_localized_macro() {
    let text = concat!(
        "localized! { E { A => { en: \"Enter a name\", ja: \"名前を入力\" } } }\n",
        "fn label() { \"設定\" }\n",
    );
    let found = violations(&[source("crates/voile-core/src/a.rs", text)], &[]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("設定"), "{}", found[0]);
    let in_app = violations(&[source("crates/voile-app/src/a.rs", text)], &[]);
    assert_eq!(in_app.len(), 2, "{in_app:?}");
}

#[test]
fn test_code_is_skipped_inline_and_in_its_own_files() {
    let root = concat!(
        "#[cfg(test)]\npub(crate) use x::{a, b};\n",
        "#[cfg(test)]\nmod tests;\n",
        "#[cfg(test)]\nconst A: [&str; 1] = [\"甲\"];\n",
        "#[cfg(test)]\nmod inline { fn f() { \"乙\"; } }\n",
        "fn g() { \"丙\"; }\n",
    );
    let sources = [
        source("crates/voile-app/src/browser/mod.rs", root),
        source("crates/voile-app/src/browser/tests.rs", "\"丁\""),
        source("crates/voile-app/src/browser/tests/ui.rs", "\"戊\""),
        source("crates/voile-app/src/browser/tests_more.rs", "\"己\""),
    ];
    let found = violations(&sources, &[]);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[0].contains("丙") && found[1].contains("己"));
}

#[test]
fn modules_of_a_plain_file_live_in_the_folder_of_the_same_name() {
    let sources = [
        source("crates/voile-core/src/a.rs", "#[cfg(test)]\nmod tests;"),
        source("crates/voile-core/src/a/tests.rs", "\"甲\""),
        source("crates/voile-core/src/tests.rs", "\"乙\""),
    ];
    let found = violations(&sources, &[]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("乙"));
}

#[test]
fn exceptions_must_still_be_needed() {
    let app = |text| source("crates/voile-app/src/browser/a.rs", text);
    let nothing = Vec::<String>::new();
    let allowed = [Allowed {
        path: "crates/voile-app/src/browser/a.rs",
        text: "、",
        reason: "使用者輸入的分隔字元",
    }];
    assert_eq!(violations(&[app("'、'")], &allowed), nothing);
    assert_eq!(violations(&[app("\"關閉\"")], &allowed).len(), 2);
}
