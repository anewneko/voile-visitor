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
fn the_key_list_covers_the_new_entry_points() {
    let keys = |action: &str| {
        KEYS.iter()
            .find(|(name, _)| *name == action)
            .map_or_else(|| panic!("快捷鍵一覽有「{action}」"), |(_, keys)| *keys)
    };
    assert!(keys("設定").contains("Ctrl+,"));
    assert!(keys("關於").contains("F1"));
    assert!(keys("鎖定／解除鎖定目前分頁的編輯").contains("Ctrl+E"));
    assert!(keys("Esc").starts_with("依序：關閉彈窗、「⋯」選單或右鍵選單 →"));
    assert!(
        KEYS.iter()
            .all(|(_, keys)| !keys.contains("工具列「") || keys.contains("工具列「檔案樹」"))
    );
}
