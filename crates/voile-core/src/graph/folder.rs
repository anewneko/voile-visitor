use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use super::GraphError;
use super::dest::{Written, resolve, same_path};
use super::relocate::{MoveReport, PlannedEdit, absolute, check_place, read, write_edits};
use super::rewrite::{Rewrite, rewrite};
use crate::draft::ContentHash;
use crate::library::{Library, LibraryEntry, Registry, library_within, relative_to};

const PATIENCE: Duration = Duration::from_secs(3);
const PAUSE: Duration = Duration::from_millis(50);

/// 資料夾改名前算好的所有修改。用 [`rename_folder`] 執行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderPlan {
    /// 資料夾所屬的書庫。
    pub library: LibraryEntry,
    /// 原本的位置（絕對路徑）。
    pub from: PathBuf,
    /// 新位置（絕對路徑）。
    pub to: PathBuf,
    /// 裡面的文件（原本的位置）與規劃時內容的雜湊值。
    pub documents: Vec<(PathBuf, ContentHash)>,
    /// 需要改寫連結的文件（資料夾裡面與外面），用目前的位置，依路徑排序。
    pub edits: Vec<PlannedEdit>,
    /// 無法讀取或不是 UTF-8 的文件與原因；這些文件裡的連結不會更新。
    pub unreadable: Vec<(PathBuf, String)>,
}

impl FolderPlan {
    /// `path` 是這個資料夾或在它裡面時，改名後的位置；不在裡面時為 `None`。
    pub fn destination(&self, path: &Path) -> Option<PathBuf> {
        moved(path, &self.from, &self.to)
    }
}

/// 規劃把書庫內的資料夾 `from` 改名成 `to`：檢查新位置，找出所有會因此失效的連結與圖片
/// 並算好改寫後的內容。不修改任何檔案，只會先更新索引（掃描書庫）。
///
/// 讀取整個書庫的文件，因為索引不記錄圖片。在新位置解讀仍指向同一個檔案的連結不改。
pub fn plan_rename_folder(
    registry: &Registry,
    from: &Path,
    to: &Path,
) -> Result<FolderPlan, GraphError> {
    let from = absolute(from)?;
    let to = absolute(to)?;
    let entry = registry
        .library_of(&from)
        .ok_or_else(|| GraphError::NotInLibrary { path: from.clone() })?
        .clone();
    check_folder(registry, &entry, &from, &to)?;
    let root = Some(entry.root());
    let mut plan = FolderPlan {
        library: entry.clone(),
        from: from.clone(),
        to: to.clone(),
        documents: Vec::new(),
        edits: Vec::new(),
        unreadable: Vec::new(),
    };
    for path in listed(registry, &entry)? {
        let (source, base) = match read(&path) {
            Ok(found) => found,
            Err(error) => {
                plan.unreadable.push((path, error.to_string()));
                continue;
            }
        };
        let target = moved(&path, &from, &to);
        if target.is_some() {
            plan.documents.push((path.clone(), base));
        }
        let rewrite = follow_folder(&source, &path, target.as_deref(), root, (&from, &to));
        if rewrite.is_changed() {
            plan.edits.push(PlannedEdit {
                path,
                base,
                rewrite,
            });
        }
    }
    Ok(plan)
}

/// 執行 [`plan_rename_folder`] 的計畫：資料夾改名、寫入改寫後的內容、更新索引。
///
/// 改名前為裡面每份文件記一筆移動紀錄。資料夾改名失敗時什麼都不改（也撤回移動紀錄）；
/// 剛停止監看時系統可能暫時拒絕，會重試幾秒。之後的規則和 [`super::execute`] 相同。
pub fn rename_folder(registry: &Registry, plan: &FolderPlan) -> Result<MoveReport, GraphError> {
    check_folder(registry, &plan.library, &plan.from, &plan.to)?;
    let library = Library::open(&plan.library, &registry.index_file(&plan.library));
    let place = |path: &Path| plan.destination(path).unwrap_or_else(|| path.to_path_buf());
    let moves: Vec<(PathBuf, PathBuf, ContentHash)> = plan
        .documents
        .iter()
        .map(|(path, base)| (path.clone(), place(path), *base))
        .collect();
    let records = match &library {
        Ok(library) => library.record_moves(&moves),
        Err(_) => Ok(Vec::new()),
    };
    if let Err(source) = patiently(|| fs::rename(&plan.from, &plan.to)) {
        if let (Ok(library), Ok(ids)) = (&library, &records) {
            for id in ids {
                let _ = library.forget_move(*id);
            }
        }
        return Err(GraphError::Move {
            from: plan.from.clone(),
            to: plan.to.clone(),
            source,
        });
    }
    let edits: Vec<PlannedEdit> = plan
        .edits
        .iter()
        .map(|edit| PlannedEdit {
            path: place(&edit.path),
            ..edit.clone()
        })
        .collect();
    let mut report = write_edits(edits.iter());
    let mut changed = vec![plan.from.clone(), plan.to.clone()];
    changed.extend(edits.into_iter().map(|edit| edit.path));
    let indexed = library.and_then(|mut library| library.apply(&changed));
    report.index_problem = records
        .err()
        .or(indexed.err())
        .map(|error| error.to_string());
    Ok(report)
}

/// 資料夾 `folder` 外面有幾份文件連到裡面（含圖片）。讀取整個書庫的文件，讀不到的略過。
pub(crate) fn documents_into(
    registry: &Registry,
    entry: &LibraryEntry,
    folder: &Path,
) -> Result<usize, GraphError> {
    let root = Some(entry.root());
    let points_inside = |path: &PathBuf| {
        let Ok((source, _)) = read(path) else {
            return false;
        };
        super::links(&crate::document::Document::new(source))
            .iter()
            .filter_map(|link| resolve(&link.dest, path, root))
            .any(|target| !target.same_document && relative_to(folder, &target.path).is_some())
    };
    Ok(listed(registry, entry)?
        .iter()
        .filter(|path| relative_to(folder, path).is_none())
        .filter(|path| points_inside(path))
        .count())
}

fn listed(registry: &Registry, entry: &LibraryEntry) -> Result<Vec<PathBuf>, GraphError> {
    let mut library = Library::open(entry, &registry.index_file(entry))?;
    library.scan(|_| {})?;
    let documents = library.documents()?;
    Ok(documents
        .into_iter()
        .map(|document| document.path)
        .collect())
}

fn check_folder(
    registry: &Registry,
    entry: &LibraryEntry,
    from: &Path,
    to: &Path,
) -> Result<(), GraphError> {
    if let Some(inner) = library_within(registry, from) {
        return Err(GraphError::HoldsLibrary { name: inner.name() });
    }
    let meta = fs::symlink_metadata(from).and_then(|meta| {
        if meta.is_dir() {
            Ok(())
        } else {
            Err(io::Error::from(io::ErrorKind::NotADirectory))
        }
    });
    meta.map_err(|source| GraphError::Read {
        path: from.to_path_buf(),
        source,
    })?;
    check_place(entry, from, to)
}

fn moved(path: &Path, from: &Path, to: &Path) -> Option<PathBuf> {
    let inside = relative_to(from, path)?;
    Some(
        inside
            .split('/')
            .filter(|part| !part.is_empty())
            .fold(to.to_path_buf(), |path, part| path.join(part)),
    )
}

fn follow_folder(
    source: &str,
    path: &Path,
    target: Option<&Path>,
    root: Option<&Path>,
    (from, to): (&Path, &Path),
) -> Rewrite {
    let place = target.unwrap_or(path);
    let dir = place.parent().unwrap_or(Path::new(""));
    rewrite(source, |link, raw| {
        let resolved = resolve(&link.dest, path, root)?;
        if resolved.same_document {
            return None;
        }
        let still = resolve(&link.dest, place, root)?.path;
        let goal = moved(&resolved.path, from, to);
        let unchanged = match &goal {
            Some(goal) => still == *goal,
            None => same_path(&still, &resolved.path),
        };
        if unchanged {
            return None;
        }
        let goal = goal.unwrap_or(resolved.path);
        let written = Written::parse(raw, root).retarget(dir, root, &goal, link.angled);
        Some(keep_slash(raw, written))
    })
}

fn keep_slash(raw: &str, written: String) -> String {
    let path_end = |text: &str| text.find(['#', '>']).unwrap_or(text.len());
    let end = path_end(&written);
    if raw[..path_end(raw)].ends_with('/') && !written[..end].ends_with('/') {
        format!("{}/{}", &written[..end], &written[end..])
    } else {
        written
    }
}

fn patiently(mut attempt: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    let started = Instant::now();
    loop {
        match attempt() {
            Err(error)
                if error.kind() != io::ErrorKind::NotFound && started.elapsed() < PATIENCE =>
            {
                thread::sleep(PAUSE);
            }
            result => return result,
        }
    }
}
