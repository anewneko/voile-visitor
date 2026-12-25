use super::{Fixture, aside};
use crate::draft::ContentHash;
use crate::language::Language;
use crate::library::find_move;
use crate::organize::{MergeOptions, OrganizeError, Role, Warning, execute, plan_merge};
use crate::privacy::private_spans;

const A: &str = "---\ntags: [甲]\n---\n\n# 甲\n\n## 範例\n\n甲文\n";
const B: &str = "---\ntitle: 乙篇\ntags: [乙]\nauthor: 某\n---\n\n乙文 [範](#範例) [甲](a.md#範例)\n\n## 範例\n\n乙例\n";
const C: &str = "# 丙\r\n\r\n丙文 ![p](p.png)\r\n";

fn library(name: &str) -> Fixture {
    let fixture = Fixture::new(name);
    fixture.write("a.md", A);
    fixture.write("b.md", B);
    fixture.write("sub/c.md", C);
    fixture.write(
        "o.md",
        "[1](b.md) [2](b.md#範例) [3](sub/c.md#丙) [4](a.md#範例)\n",
    );
    fixture.scan();
    fixture
}

#[test]
fn merging_appends_documents_and_recycles_the_originals() {
    let fixture = library("merge");
    let paths = [
        fixture.path("a.md"),
        fixture.path("b.md"),
        fixture.path("sub/c.md"),
    ];
    let plan = plan_merge(
        &fixture.registry,
        &paths,
        MergeOptions::default(),
        Language::TraditionalChinese,
    )
    .unwrap();
    assert_eq!(plan.changes[0].role, Role::Absorbs(2));
    assert_eq!(plan.changes[1].role, Role::Deleted);
    assert_eq!(
        plan.warnings,
        [Warning::DroppedFields {
            path: fixture.path("b.md"),
            fields: vec!["title".to_owned(), "author".to_owned()],
        }]
    );
    let report = execute(&fixture.registry, &plan, aside).unwrap();
    assert_eq!(report.deleted.len(), 2);
    assert_eq!(
        fixture.read("a.md"),
        "---\ntags: [甲, 乙]\n---\n\n# 甲\n\n## 範例\n\n甲文\n\n# 乙篇\n\n乙文 [範](#範例-1) [甲](a.md#範例)\n\n## 範例\n\n乙例\n\n# 丙\n\n丙文 ![p](sub/p.png)\n"
    );
    assert_eq!((report.kept.len(), report.destroyed.len()), (0, 0));
    assert!(!fixture.path("b.md").exists());
    assert!(!fixture.path("sub/c.md").exists());
    assert_eq!(fixture.read("b.recycled"), B);
    assert_eq!(fixture.read("sub/c.recycled"), C);
    assert_eq!(
        fixture.read("o.md"),
        "[1](a.md#乙篇) [2](a.md#範例-1) [3](a.md#丙) [4](a.md#範例)\n"
    );
    let record = find_move(&fixture.registry, &paths[1], ContentHash::of(B))
        .unwrap()
        .unwrap();
    assert_eq!(record.to, paths[0]);
}

#[test]
fn markers_in_titles_are_plain_text_in_the_redirect() {
    let fixture = Fixture::new("merge-heading-markers");
    let paths = [
        fixture.write("a.md", "# 帳密 >!pw!<\n\n甲\n"),
        fixture.write("b.md", "# 乙\n\n乙文\n"),
    ];
    fixture.scan();
    let options = MergeOptions {
        demote: false,
        redirect: true,
    };
    let plan = plan_merge(
        &fixture.registry,
        &paths,
        options,
        Language::TraditionalChinese,
    )
    .unwrap();
    execute(&fixture.registry, &plan, aside).unwrap();
    let redirect = fixture.read("b.md");
    assert!(
        redirect.contains("[帳密 \\>!pw\\!<](a.md#乙)"),
        "{redirect}"
    );
    assert_eq!(private_spans(&redirect), []);
}

#[test]
fn redirects_are_written_in_the_chosen_language() {
    for (language, notice) in [
        (Language::TraditionalChinese, "本文已合併到 ["),
        (Language::English, "This document was merged into ["),
        (Language::Japanese, "このドキュメントは ["),
    ] {
        let fixture = library("merge-redirect-language");
        let paths = [fixture.path("a.md"), fixture.path("b.md")];
        let options = MergeOptions {
            demote: false,
            redirect: true,
        };
        let plan = plan_merge(&fixture.registry, &paths, options, language).unwrap();
        execute(&fixture.registry, &plan, aside).unwrap();
        let redirect = fixture.read("b.md");
        assert!(redirect.contains(notice), "{redirect}");
    }
}

#[test]
fn redirects_and_demotion_are_optional() {
    let fixture = library("merge-redirect");
    let paths = [fixture.path("a.md"), fixture.path("b.md")];
    let options = MergeOptions {
        demote: true,
        redirect: true,
    };
    let plan = plan_merge(
        &fixture.registry,
        &paths,
        options,
        Language::TraditionalChinese,
    )
    .unwrap();
    assert_eq!(plan.changes[1].role, Role::Redirect);
    execute(&fixture.registry, &plan, aside).unwrap();
    assert_eq!(
        fixture.read("a.md"),
        "---\ntags: [甲, 乙]\n---\n\n# 甲\n\n## 範例\n\n甲文\n\n## 乙篇\n\n乙文 [範](#範例-1) [甲](a.md#範例)\n\n### 範例\n\n乙例\n"
    );
    assert_eq!(
        fixture.read("b.md"),
        "---\ntitle: 乙篇\ntags: [乙]\nauthor: 某\n---\n\n本文已合併到 [甲](a.md#乙篇)\n"
    );
    assert_eq!(
        fixture.read("o.md"),
        "[1](a.md#乙篇) [2](a.md#範例-1) [3](sub/c.md#丙) [4](a.md#範例)\n"
    );
}

#[test]
fn merging_needs_two_different_documents() {
    let fixture = library("merge-refused");
    let a = fixture.path("a.md");
    assert!(matches!(
        plan_merge(
            &fixture.registry,
            std::slice::from_ref(&a),
            MergeOptions::default(),
            Language::TraditionalChinese
        ),
        Err(OrganizeError::TooFew)
    ));
    assert!(matches!(
        plan_merge(
            &fixture.registry,
            &[a.clone(), a],
            MergeOptions::default(),
            Language::TraditionalChinese
        ),
        Err(OrganizeError::Duplicate { .. })
    ));
}
