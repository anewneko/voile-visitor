use std::path::Path;

#[cfg(windows)]
pub(super) fn show(path: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    Command::new("explorer.exe")
        .raw_arg(select_argument(path))
        .spawn()
        .map(drop)
        .map_err(|error| error.to_string())
}

#[cfg(not(windows))]
pub(super) fn show(path: &Path) -> Result<(), String> {
    let folder = path.parent().unwrap_or(path);
    open::that_detached(folder).map_err(|error| error.to_string())
}

#[cfg(any(windows, test))]
pub(super) fn select_argument(path: &Path) -> std::ffi::OsString {
    let mut argument = std::ffi::OsString::from("/select,\"");
    argument.push(path);
    argument.push("\"");
    argument
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{select_argument, show};

    #[test]
    fn the_path_is_always_quoted() {
        let path = Path::new(r"C:\我的 文件\a,b 筆記.md");
        assert_eq!(
            select_argument(path),
            r#"/select,"C:\我的 文件\a,b 筆記.md""#
        );
    }

    #[test]
    #[ignore = "會開啟檔案總管視窗，供人工檢視：設定 VOILE_EXPLORER_PATH 後執行"]
    fn explorer_selects_the_file() {
        let path = std::env::var_os("VOILE_EXPLORER_PATH").expect("要設定 VOILE_EXPLORER_PATH");
        show(Path::new(&path)).expect("可啟動檔案總管");
    }
}
