use std::path::PathBuf;
use std::time::Duration;

use voile_core::disk::SlowDisk;
use voile_core::draft::{ContentHash, Draft};
use voile_core::link::HistoryEntry;

use super::harness::{Files, Harness, long_document};
use super::tagging::shows;
use crate::browser::{Go, Message};

struct Opening {
    files: Files,
    harness: Harness,
    disk: SlowDisk,
}

impl Opening {
    fn ready(text: &str) -> Self {
        let files = Files::new();
        let path = files.write("a.md", text);
        files.write("b.md", &long_document("乙", &["一", "二"]));
        files.write("c.md", "# 丙\n");
        let harness = Harness::with_drafts(&[path], &files.path("drafts"));
        let disk = SlowDisk::held(&files.path(""));
        Self {
            files,
            harness,
            disk,
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.files.path(name)
    }

    fn go(&mut self, name: &str) {
        let entry = HistoryEntry::new(self.path(name), None);
        self.harness.send(Message::Go(Go::Push(entry)));
    }

    fn finish(&mut self) {
        self.disk.release();
        self.harness.finish();
    }

    fn title(&self) -> String {
        let source = self.harness.loaded().document.source();
        source.lines().next().unwrap_or_default().to_owned()
    }
}

#[test]
fn the_old_page_stays_until_the_next_one_arrives() {
    let mut opening = Opening::ready("# 甲\n");
    opening.harness.hold();
    opening.go("b.md");
    assert_eq!(opening.harness.active_path(), opening.path("a.md"));
    assert_eq!(opening.title(), "# 甲");
    opening.finish();
    assert_eq!(opening.harness.active_path(), opening.path("b.md"));
    assert_eq!(opening.title(), "# 乙");
}

#[test]
fn opening_another_file_drops_the_late_one() {
    let mut opening = Opening::ready("# 甲\n");
    opening.harness.hold();
    opening.go("b.md");
    opening.go("c.md");
    opening.harness.held.as_mut().unwrap().reverse();
    opening.finish();
    assert_eq!(opening.harness.active_path(), opening.path("c.md"));
    assert_eq!(opening.title(), "# 丙");
}

#[test]
fn going_back_before_the_page_arrives_stays_on_the_old_page() {
    let mut opening = Opening::ready("# 甲\n");
    opening.harness.hold();
    opening.go("b.md");
    opening.harness.send(Message::Go(Go::Back));
    opening.finish();
    assert_eq!(opening.harness.active_path(), opening.path("a.md"));
    assert_eq!(opening.title(), "# 甲");
    opening.harness.send(Message::Forward);
    assert_eq!(opening.title(), "# 乙");
}

#[test]
fn closing_or_switching_tabs_before_the_page_arrives_is_safe() {
    let mut opening = Opening::ready("# 甲\n");
    let first = opening.harness.active().id;
    opening.harness.hold();
    let paths = vec![opening.path("b.md"), opening.path("c.md")];
    opening.harness.send(Message::FilesChosen(paths));
    let ids: Vec<_> = opening
        .harness
        .browser
        .tabs
        .iter()
        .map(|tab| tab.id)
        .collect();
    opening.harness.send(Message::Go(Go::Activate(ids[2])));
    opening.harness.send(Message::CloseTab(ids[1]));
    opening.harness.send(Message::Go(Go::Activate(first)));
    opening.harness.type_at_start(0, "改");
    assert_eq!(opening.title(), "改# 甲");
    opening.finish();
    opening.harness.send(Message::Go(Go::Activate(first)));
    assert_eq!(opening.title(), "改# 甲");
    let names = [opening.path("a.md"), opening.path("c.md")];
    assert_eq!(opening.harness.tab_paths(), names);
    let late = opening.harness.loaded_of(ids[2]).document.source();
    assert_eq!(late, "# 丙\n");
}

#[test]
fn edits_made_while_the_next_page_loads_become_a_draft() {
    let mut opening = Opening::ready("甲\n");
    opening.harness.hold();
    opening.go("b.md");
    opening.harness.type_at_start(0, "改");
    opening.finish();
    assert_eq!(opening.title(), "# 乙");
    let draft = opening.harness.store().load(&opening.path("a.md")).unwrap();
    assert_eq!(draft.unwrap().text, "改甲\n");
    opening.harness.send(Message::Back);
    assert_eq!(opening.title(), "改甲");
    assert!(opening.harness.active().is_modified());
}

#[test]
fn edits_made_while_the_same_page_reloads_are_kept() {
    let mut opening = Opening::ready("甲\n");
    opening.harness.hold();
    opening.harness.send(Message::Go(Go::Reload));
    opening.harness.type_at_start(0, "改");
    opening.finish();
    assert_eq!(opening.title(), "改甲");
    assert!(opening.harness.active().is_modified());
    assert_eq!(opening.harness.prompt(), None);
}

#[test]
fn a_late_page_still_restores_its_draft_anchor_and_place() {
    let mut opening = Opening::ready("# 甲\n");
    let b = opening.path("b.md");
    let text = std::fs::read_to_string(&b).unwrap();
    let edited = text.replace("後記 0", "後記改");
    let draft = Draft::new(b.clone(), ContentHash::of(&text), edited.clone());
    opening.disk.release();
    opening.harness.store().save(&draft).unwrap();
    opening.disk = SlowDisk::held(&opening.files.path(""));
    opening.harness.hold();
    let entry = HistoryEntry::new(b, Some("二".to_owned()));
    opening.harness.send(Message::Go(Go::Push(entry)));
    opening.finish();
    assert_eq!(opening.harness.loaded().document.source(), edited);
    assert!(opening.harness.status().starts_with("已還原"));
    let heading = opening.harness.heading_block("二");
    assert_eq!(opening.harness.top_block().0, heading);

    let place = opening.harness.heading_block("一") + 3;
    opening.harness.scroll_to(place);
    opening.harness.send(Message::Back);
    let slow = SlowDisk::delaying(&opening.files.path(""), Duration::from_millis(60));
    opening.harness.send(Message::Forward);
    drop(slow);
    assert_eq!(opening.harness.top_block().0, place);
}

#[test]
fn the_loading_notice_appears_only_when_the_disk_is_slow() {
    let mut opening = Opening::ready("# 甲\n");
    opening.disk.release();
    opening.go("b.md");
    opening.go("c.md");
    assert!(!opening.harness.was_slow);

    opening.disk = SlowDisk::delaying(&opening.files.path(""), Duration::from_millis(500));
    opening.harness.hold();
    opening.go("b.md");
    assert!(!shows(&opening.harness.browser, "載入中…"));
    opening.harness.finish();
    assert!(opening.harness.was_slow);
    assert_eq!(opening.title(), "# 乙");
    assert!(!shows(&opening.harness.browser, "載入中…"));
}

#[test]
fn the_loading_notice_replaces_the_page_and_names_the_target() {
    let mut opening = Opening::ready("# 甲\n");
    opening.harness.hold();
    opening.go("b.md");
    let id = opening.harness.active().id;
    let tab = opening.harness.browser.tab_mut(id).unwrap();
    tab.loading.as_mut().unwrap().slow = true;
    opening.harness.browser.sync_address();
    assert!(shows(&opening.harness.browser, "載入中…"));
    let target = opening.path("b.md").display().to_string();
    assert_eq!(opening.harness.browser.address, target);
    opening.harness.send(Message::Go(Go::Back));
    assert!(!shows(&opening.harness.browser, "載入中…"));
    let kept = opening.path("a.md").display().to_string();
    assert_eq!(opening.harness.browser.address, kept);
}
