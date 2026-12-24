use std::fs;
use std::path::Path;

use voile_core::privacy::keeps_private;
use voile_core::tags::TagError;

pub(crate) fn check(
    path: &Path,
    change: impl FnOnce(&str) -> Result<Option<String>, TagError>,
) -> Result<(), String> {
    let Ok(before) = fs::read_to_string(path) else {
        return Ok(());
    };
    match change(&before) {
        Ok(Some(after)) if !keeps_private(&before, &after) => Err(format!(
            "這個操作會影響 {} 裡的防窺（>!…!<），沒有做任何修改。請使用者自己處理",
            path.display()
        )),
        _ => Ok(()),
    }
}
