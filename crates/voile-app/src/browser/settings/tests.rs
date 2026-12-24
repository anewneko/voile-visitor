use std::collections::HashSet;

use super::keys::KEYS;
use super::remote::size_label;

#[test]
fn cache_sizes_read_in_kilobytes_or_megabytes() {
    assert_eq!(size_label(0), "0 MB");
    assert_eq!(size_label(1), "1 KB");
    assert_eq!(size_label(1536), "2 KB");
    assert_eq!(size_label(1024 * 1024), "1 MB");
    assert_eq!(size_label(200 * 1024 * 1024), "200 MB");
    assert_eq!(size_label(12 * 1024 * 1024 + 300 * 1024), "12.3 MB");
}

#[test]
fn the_key_list_has_the_six_groups_in_order() {
    let titles: Vec<_> = KEYS.iter().map(|group| group.title.clone()).collect();
    assert_eq!(
        titles,
        [
            "檔案與分頁",
            "瀏覽與搜尋",
            "編輯",
            "編輯框內",
            "書庫與檔案樹",
            "選單與介面",
        ]
    );
}

#[test]
fn every_row_has_keys_and_names_are_unique_within_a_group() {
    for group in KEYS {
        let mut names = HashSet::new();
        for shortcut in group.shortcuts {
            assert!(!shortcut.keys.is_empty(), "{}", shortcut.action);
            assert!(
                shortcut
                    .keys
                    .iter()
                    .all(|alternatives| !alternatives.is_empty()
                        && alternatives.iter().all(|key| !key.to_string().is_empty())),
                "{}",
                shortcut.action
            );
            assert!(
                names.insert(shortcut.action.to_string()),
                "{}",
                shortcut.action
            );
        }
    }
}

#[test]
fn the_key_list_covers_the_new_entry_points() {
    let keys = |title: &str, action: &str| {
        KEYS.iter()
            .filter(|group| group.title == title)
            .flat_map(|group| group.shortcuts)
            .find(|shortcut| shortcut.action == action)
            .map_or_else(
                || panic!("快捷鍵一覽有「{action}」"),
                |shortcut| shortcut.keys.concat(),
            )
    };
    assert_eq!(keys("選單與介面", "設定"), ["Ctrl+,"]);
    assert_eq!(keys("選單與介面", "關於"), ["F1"]);
    assert_eq!(keys("編輯", "編輯與鎖定切換"), ["Ctrl+E"]);
    assert_eq!(keys("選單與介面", "關閉彈窗或選單"), ["Esc"]);
    assert_eq!(keys("編輯", "離開編輯"), ["Esc"]);
}
