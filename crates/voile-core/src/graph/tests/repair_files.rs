use std::fs;

use super::repair::missing;
use super::{Fixture, TempDir};
use crate::batch::SkipReason;
use crate::graph::{
    BrokenTarget, RepairError, Replacement, broken_links, create_missing, plan_creation,
    plan_repair, repair,
};

fn fixed(source: &str, new: &str) -> (Vec<u8>, usize, usize) {
    let fixture = Fixture::new("repair-bytes");
    fixture.write(new, "# 新\n\n## 節\n");
    let path = fixture.write("筆記/a.md", source);
    fixture.scan();
    let to = Replacement::Document(fixture.path(new));
    let plan = plan_repair(&fixture.registry, &missing(&fixture, "筆記/舊 檔.md"), &to).unwrap();
    let report = repair(&fixture.registry, &plan).unwrap();
    let unwritable = plan.unwritable.iter().map(|(_, count)| count).sum();
    let count = report.updated.iter().map(|(_, count)| count).sum();
    (fs::read(path).unwrap(), count, unwritable)
}

#[test]
fn only_the_destinations_change_byte_for_byte() {
    let source = "\u{feff}---\r\ntitle: 甲  \r\n---\r\n\r\n# 甲\t\r\n\r\n\
        角括號 [一](<舊 檔.md#節> \"標題\")，編碼 [二](%E8%88%8A%20%E6%AA%94.md#%E7%AF%80)，\r\n\
        空白編碼 [三](./舊%20檔.md)、根目錄 [四](</筆記/舊 檔.md>)、[五][甲]。  \r\n\
        ![圖](<舊 檔.md>) `[程式](<舊 檔.md>)`\r\n\r\n\
        [甲]: <舊 檔.md#節>  'x'\r\n\r\n\r\n混用\n換行 \\[不是](<舊 檔.md>)";
    let expected = "\u{feff}---\r\ntitle: 甲  \r\n---\r\n\r\n# 甲\t\r\n\r\n\
        角括號 [一](<新 檔.md#節> \"標題\")，編碼 [二](%E6%96%B0%20%E6%AA%94.md#%E7%AF%80)，\r\n\
        空白編碼 [三](./新%20檔.md)、根目錄 [四](</筆記/新 檔.md>)、[五][甲]。  \r\n\
        ![圖](<舊 檔.md>) `[程式](<舊 檔.md>)`\r\n\r\n\
        [甲]: <新 檔.md#節>  'x'\r\n\r\n\r\n混用\n換行 \\[不是](<舊 檔.md>)";
    let (bytes, count, unwritable) = fixed(source, "筆記/新 檔.md");
    assert_eq!(String::from_utf8(bytes).unwrap(), expected);
    assert_eq!((count, unwritable), (5, 0));
}

#[test]
fn a_destination_written_with_entities_is_reported_and_left_alone() {
    let source = "[一](<舊 檔&#46;md>) [二](<舊 檔.md>)\n";
    let (bytes, count, unwritable) = fixed(source, "筆記/新.md");
    assert_eq!(
        String::from_utf8(bytes).unwrap(),
        "[一](<舊 檔&#46;md>) [二](<新.md>)\n"
    );
    assert_eq!((count, unwritable), (1, 1));
}

#[test]
fn heading_repairs_only_touch_the_fragment() {
    let fixture = Fixture::new("repair-fragment");
    fixture.write("b (1).md", "# 乙\n\n## New (Name) 名稱\n");
    let source = "\u{feff}[一](b%20(1).md#old-name \"題\")\r\n[二](<./b (1).md#Old Name>)\r\n\
        [三](b%20%281%29.md#%6Fld-name)\r\n\r\n[丁]: </b (1).md#old-name>\r\n[戊](<b (1).md>)";
    fixture.write("a.md", source);
    fixture.scan();
    let target = BrokenTarget {
        path: fixture.path("b (1).md"),
        heading: Some("old-name".to_owned()),
    };
    let to = Replacement::Heading("new-name-名稱".to_owned());
    let plan = plan_repair(&fixture.registry, &target, &to).unwrap();
    repair(&fixture.registry, &plan).unwrap();
    assert_eq!(
        fixture.read("a.md"),
        "\u{feff}[一](b%20(1).md#new-name-名稱 \"題\")\r\n[二](<./b (1).md#new-name-名稱>)\r\n\
         [三](b%20%281%29.md#new-name-%E5%90%8D%E7%A8%B1)\r\n\r\n\
         [丁]: </b (1).md#new-name-名稱>\r\n[戊](<b (1).md>)"
    );
    let left = broken_links(&fixture.registry, &fixture.entry).unwrap();
    assert_eq!(left, []);
}

#[test]
fn documents_changed_after_planning_or_taken_out_are_not_written() {
    let fixture = Fixture::new("repair-changed");
    fixture.write("new.md", "# 新\n");
    for name in ["a.md", "b.md", "c.md", "d.md"] {
        fixture.write(name, "[一](old.md)\r\n");
    }
    fixture.scan();
    let to = Replacement::Document(fixture.path("new.md"));
    let target = missing(&fixture, "old.md");
    let mut plan = plan_repair(&fixture.registry, &target, &to).unwrap();
    plan.edits.retain(|edit| edit.relative != "b.md");
    fixture.write("c.md", "別人寫的 [一](old.md)\r\n");
    fs::remove_file(fixture.path("d.md")).unwrap();
    let report = repair(&fixture.registry, &plan).unwrap();
    assert_eq!(report.updated, [(fixture.path("a.md"), 1)]);
    let skipped: Vec<_> = report
        .skipped
        .iter()
        .map(|skipped| (skipped.path.clone(), skipped.reason.clone()))
        .collect();
    assert_eq!(
        skipped,
        [
            (fixture.path("c.md"), SkipReason::Changed),
            (fixture.path("d.md"), SkipReason::Missing),
        ]
    );
    assert_eq!(fixture.read("a.md"), "[一](new.md)\r\n");
    assert_eq!(fixture.read("b.md"), "[一](old.md)\r\n");
    assert_eq!(fixture.read("c.md"), "別人寫的 [一](old.md)\r\n");
    assert!(!fixture.path("d.md").exists());
}

#[test]
fn creating_the_missing_document_clears_the_broken_link() {
    let fixture = Fixture::new("repair-create");
    let source = "[一](新/的%20資料夾/x.md) [二](新/的%20資料夾/x.md#節)\n";
    fixture.write("a.md", source);
    fixture.scan();
    let path = fixture.path("新/的 資料夾/x.md");
    let creation = plan_creation(&fixture.registry, &path).unwrap();
    assert_eq!(
        creation.folders,
        [fixture.path("新"), fixture.path("新/的 資料夾")]
    );
    assert!(!fixture.path("新").exists());
    let created = create_missing(&fixture.registry, &path).unwrap();
    assert_eq!((created.path.clone(), created.index_problem), (path, None));
    assert_eq!(fs::read(&created.path).unwrap(), b"");
    assert_eq!(fixture.read("a.md"), source);
    let left = broken_links(&fixture.registry, &fixture.entry).unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].target.heading.as_deref(), Some("節"));
}

#[test]
fn nothing_is_created_outside_the_library_or_over_an_existing_file() {
    let fixture = Fixture::new("repair-refuse");
    fixture.scan();
    let create = |path: &std::path::Path| {
        create_missing(&fixture.registry, path).map_err(|error| error.to_string())
    };
    let outside = TempDir::new("repair-outside");
    let away = outside.0.join("x.md");
    assert!(create(&away).unwrap_err().contains("不在任何書庫內"));
    assert!(!away.exists());
    let up = fixture.path("../repair-refuse-up.md");
    assert!(create(&up).unwrap_err().contains("不在任何書庫內"));
    assert!(!up.exists());
    let kept = fixture.write("a.md", "內容\n");
    assert!(create(&kept).unwrap_err().contains("已經存在"));
    assert!(
        create(&fixture.path("a.md/b.md"))
            .unwrap_err()
            .contains("是檔案")
    );
    assert_eq!(fixture.read("a.md"), "內容\n");
    for (name, reason) in [
        ("圖.png", "不會被書庫收錄"),
        ("沒有副檔名", "不會被書庫收錄"),
        (".隱藏/x.md", "不會被書庫收錄"),
        ("node_modules/x.md", "不會被書庫收錄"),
        ("新/a?.md", "不能包含"),
        ("新 /a.md", "不能是空白"),
        ("CON.md", "保留"),
    ] {
        let error = create(&fixture.path(name)).unwrap_err();
        assert!(error.contains(reason), "{name}：{error}");
    }
    assert!(!fixture.path("新").exists());
}

#[cfg(windows)]
#[test]
fn nothing_is_created_through_a_junction() {
    let fixture = Fixture::new("repair-junction");
    let outside = TempDir::new("repair-junction-outside");
    let link = fixture.path("捷徑");
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&link)
        .arg(&outside.0)
        .output()
        .unwrap();
    assert!(made.status.success());
    let result = create_missing(&fixture.registry, &fixture.path("捷徑/x.md"));
    assert!(matches!(result, Err(RepairError::Shortcut { .. })));
    assert!(!outside.0.join("x.md").exists());
    fs::remove_dir(&link).unwrap();
}
