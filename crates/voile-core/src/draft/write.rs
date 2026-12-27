use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::disk::reach;
use crate::language::PathFault;

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

/// 以「寫暫存檔再改名」的方式寫入檔案，寫到一半失敗或當機都不會毀掉原檔。
///
/// 暫存檔建在同一個資料夾（同一個磁碟區，改名才是原子操作），寫完先 `sync_all` 再改名蓋過原檔。
/// 失敗時刪除暫存檔，原檔維持原樣。`path` 是符號連結時寫入連結的目標，連結本身保留。
pub fn write_atomically(path: &Path, bytes: &[u8]) -> io::Result<()> {
    replace_with(path, |file| file.write_all(bytes))
}

pub(crate) fn replace_with(
    path: &Path,
    fill: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<()> {
    reach(path);
    let target = link_target(path);
    let temp = temp_path(&target)?;
    let result = write_temp(&temp, &target, fill).and_then(|()| fs::rename(&temp, &target));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

fn link_target(path: &Path) -> PathBuf {
    let is_link = fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink());
    if is_link && let Ok(resolved) = fs::canonicalize(path) {
        return resolved;
    }
    path.to_path_buf()
}

fn temp_path(target: &Path) -> io::Result<PathBuf> {
    let name = target.file_name().ok_or(PathFault::NoFileName)?;
    let serial = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
    let mut temp_name = std::ffi::OsString::from(".");
    temp_name.push(name);
    temp_name.push(format!(".{}-{serial}.voile-tmp", std::process::id()));
    Ok(target.with_file_name(temp_name))
}

fn write_temp(
    temp: &Path,
    target: &Path,
    fill: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<()> {
    let mut output = File::options().write(true).create_new(true).open(temp)?;
    fill(&mut output)?;
    output.sync_all()?;
    drop(output);
    keep_permissions(temp, target);
    Ok(())
}

#[cfg(unix)]
fn keep_permissions(temp: &Path, target: &Path) {
    if let Ok(meta) = fs::metadata(target) {
        let _ = fs::set_permissions(temp, meta.permissions());
    }
}

#[cfg(not(unix))]
fn keep_permissions(_temp: &Path, _target: &Path) {}
