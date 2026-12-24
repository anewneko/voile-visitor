use std::fs;
use std::path::Path;

use voile_core::draft::ContentHash;
use voile_core::privacy::redact;
use voile_core::watch::{self, Reaction};

use super::{EditParams, InsertParams, edit_book, insert_section};
use crate::creating::{CreateParams, create_book};
use crate::fixture::Fixture;
use crate::organizing::{MoveParams, move_book};
use crate::reading::{ReadParams, read_book};
use crate::retagging::{Change, TagParams, retag};
use crate::versions::Versions;

const SECRETS: &str =
    "\u{feff}# 主機\r\n\r\n帳號：admin\r\n密碼：>!hunter2!<\r\n\r\n說明\r\n\r\n尾巴";

struct Desk {
    fixture: Fixture,
    versions: Versions,
}

impl Desk {
    fn new(name: &str) -> Self {
        Self {
            fixture: Fixture::new(name),
            versions: Versions::default(),
        }
    }

    fn version(&self, path: &str) -> String {
        let params = ReadParams {
            path: path.to_owned(),
            library: None,
        };
        let read = read_book(self.fixture.options(), &params).unwrap();
        self.versions.issue(&read.book.path, read.stamp)
    }

    fn edit(&self, path: &str, old: &str, new: &str, version: &str) -> Result<String, String> {
        let params = EditParams {
            path: path.to_owned(),
            library: None,
            old_text: old.to_owned(),
            new_text: new.to_owned(),
            version: version.to_owned(),
        };
        edit_book(self.fixture.options(), &self.versions, &params).map(|written| written.version)
    }

    fn insert(&self, path: &str, text: &str, version: &str) -> Result<String, String> {
        let params = InsertParams {
            path: path.to_owned(),
            library: None,
            section: "主機".to_owned(),
            text: text.to_owned(),
            version: version.to_owned(),
        };
        insert_section(self.fixture.options(), &self.versions, &params)
            .map(|written| written.version)
    }

    fn create(&self, relative: &str, content: &str) -> String {
        let params = CreateParams {
            library: "books".to_owned(),
            relative: relative.to_owned(),
            content: content.to_owned(),
        };
        create_book(self.fixture.options(), &self.versions, &params)
            .unwrap()
            .version
    }

    fn relocate(&self, path: &str, to: &str) -> Result<(), String> {
        let params = MoveParams {
            path: path.to_owned(),
            library: None,
            to: to.to_owned(),
        };
        move_book(self.fixture.options(), &params).map(drop)
    }

    fn text(&self, relative: &str) -> String {
        fs::read_to_string(self.fixture.books().join(relative)).unwrap()
    }
}

#[test]
fn edits_and_insertions_leave_everything_else_byte_for_byte() {
    let desk = Desk::new("edit");
    let path = desk.fixture.write("主機.md", SECRETS);
    let absolute = path.display().to_string();
    let version = desk.version("主機.md");
    let version = desk
        .edit(&absolute, "說明", "新的說明\n第二行", &version)
        .unwrap();
    let version = desk.edit("主機.md", "admin", "root", &version).unwrap();
    let version = desk.insert("主機.md", "加在最後", &version).unwrap();
    assert_eq!(
        desk.text("主機.md"),
        "\u{feff}# 主機\r\n\r\n帳號：root\r\n密碼：>!hunter2!<\r\n\r\n新的說明\r\n第二行\r\n\r\n尾巴\r\n\r\n加在最後"
    );
    assert!(desk.edit("主機.md", "尾巴", "", &version).is_ok());
}

#[test]
fn an_outdated_or_unknown_version_writes_nothing() {
    let desk = Desk::new("edit-version");
    desk.fixture.write("主機.md", SECRETS);
    desk.fixture.write("別份.md", SECRETS);
    let old = desk.version("主機.md");
    let other = desk.version("別份.md");
    desk.fixture.write("主機.md", "使用者改過的說明\n");
    let refusal = desk.edit("主機.md", "說明", "AI", &old).unwrap_err();
    assert!(refusal.contains("read_book"), "{refusal}");
    for version in ["", "0", &other] {
        assert_eq!(
            desk.edit("主機.md", "說明", "AI", version),
            Err(refusal.clone())
        );
    }
    assert_eq!(desk.insert("主機.md", "AI", &old), Err(refusal));
    assert_eq!(desk.text("主機.md"), "使用者改過的說明\n");
    let fresh = desk.version("主機.md");
    let next = desk.edit("主機.md", "說明", "AI", &fresh).unwrap();
    assert!(desk.edit("主機.md", "AI", "x", &fresh).is_err());
    assert!(desk.edit("主機.md", "AI", "x", &next).is_ok());
}

#[test]
fn a_right_guess_answers_exactly_like_a_wrong_one() {
    let desk = Desk::new("edit-guess");
    desk.fixture.write("主機.md", SECRETS);
    let version = desk.version("主機.md");
    let [right, wrong] =
        ["hunter2", "letmein"].map(|guess| desk.edit("主機.md", guess, "x", &version));
    assert!(right.is_err());
    assert_eq!(right, wrong);
    assert_eq!(desk.text("主機.md"), SECRETS);
}

#[test]
fn versions_do_not_tell_whether_two_texts_are_equal() {
    let desk = Desk::new("edit-equal");
    let secret = "密碼：>!hunter2!<\n\n尾\n";
    desk.fixture.write("a.md", secret);
    let first = desk.version("a.md");
    assert_ne!(first, desk.version("a.md"));
    for guess in ["hunter2", "letmein"] {
        let copy = desk.create("猜.md", &secret.replace("hunter2", guess));
        assert_ne!(copy, first);
        desk.relocate("a.md", "搬走.md").unwrap();
        desk.relocate("猜.md", "a.md").unwrap();
        assert!(desk.edit("a.md", "尾", "x", &first).is_err(), "{guess}");
        desk.relocate("a.md", &format!("{guess}.md")).unwrap();
        desk.create("a.md", &secret.replace("hunter2", guess));
        assert!(desk.edit("a.md", "尾", "x", &first).is_err(), "{guess}");
        fs::remove_file(desk.fixture.books().join("a.md")).unwrap();
        desk.relocate("搬走.md", "a.md").unwrap();
    }
}

#[test]
fn an_open_tab_with_unsaved_changes_is_asked() {
    let desk = Desk::new("edit-watch");
    let path = desk.fixture.write("主機.md", SECRETS);
    let base = ContentHash::of(SECRETS);
    let version = desk.version("主機.md");
    desk.edit("主機.md", "說明", "AI", &version).unwrap();
    assert_eq!(watch::react(&path, base, true).unwrap(), Reaction::Conflict);
    assert!(matches!(
        watch::react(&path, base, false).unwrap(),
        Reaction::Reload(_)
    ));
}

#[test]
fn a_file_in_another_encoding_is_refused() {
    let desk = Desk::new("edit-encoding");
    let path = desk.fixture.books().join("big5.md");
    fs::write(&path, [0xb4, 0xfa, 0xb8, 0xd5]).unwrap();
    assert!(desk.edit("big5.md", "測", "試", "0").is_err());
    assert_eq!(fs::read(&path).unwrap(), [0xb4, 0xfa, 0xb8, 0xd5]);
}

fn tagging(desk: &Desk, path: &Path, change: Change) -> Result<bool, String> {
    let params = TagParams {
        path: path.display().to_string(),
        library: None,
        tags: vec!["a".to_owned()],
    };
    retag(desk.fixture.options(), &params, change).map(|result| result.written)
}

#[test]
fn removing_the_frontmatter_can_not_turn_private_text_into_a_new_one() {
    let desk = Desk::new("edit-untag");
    let text = "---\ntags: [a]\n---\n開頭\n密碼: 是 >!hunter2!<\n\n---\n";
    let path = desk.fixture.write("書.md", text);
    let version = desk.version("書.md");
    desk.edit("書.md", "開頭\n", "---\n", &version).unwrap();
    let prepared = desk.text("書.md");
    assert!(redact(&prepared).contains("（已遮蔽）"));
    assert!(!redact(prepared.strip_prefix("---\ntags: [a]\n---\n").unwrap()).contains("遮蔽"));
    let refusal = tagging(&desk, &path, Change::Remove).unwrap_err();
    assert!(refusal.contains("防窺"), "{refusal}");
    assert_eq!(desk.text("書.md"), prepared);
    let other = desk
        .fixture
        .write("別份.md", "---\ntags: [a]\n---\n密碼：>!hunter2!<\n");
    assert_eq!(tagging(&desk, &other, Change::Remove), Ok(true));
    assert_eq!(tagging(&desk, &other, Change::Add), Ok(true));
}
