use std::fs;
use std::path::Path;

/// 還沒翻成英文與日文、先顯示中文的檔案。翻完一個就移除一個，全部翻完時刪除這個檔案與
/// `untranslated!`。core 的錯誤另外計算，見 `voile_core::language::Localized`。
const PENDING: [&str; 20] = [
    "batch",
    "bookmarks",
    "completion",
    "conflict",
    "create",
    "delete",
    "editor",
    "find",
    "images",
    "library",
    "links",
    "organize",
    "outline",
    "rename",
    "repair",
    "saving",
    "search",
    "sidebar",
    "split",
    "tagging",
];

#[test]
fn the_pending_list_is_exactly_the_untranslated_files() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/i18n");
    let mut untranslated: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            let source = fs::read_to_string(path).unwrap();
            source.lines().any(|line| line == "untranslated! {")
        })
        .map(|path| path.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    untranslated.sort();
    assert_eq!(untranslated, PENDING);
}
