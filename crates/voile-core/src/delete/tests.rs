use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use super::{Contents, DeleteError, RecycleError, RecycleFault, delete, plan_delete, recycle};
use crate::graph::tests::Fixture;
use crate::library::Library;
use crate::watch::{Depth, Watcher};

fn aside(path: &Path) -> Result<PathBuf, RecycleError> {
    let bin = path.with_extension("recycled");
    fs::rename(path, &bin)
        .map_err(|error| RecycleError::Failed(RecycleFault::System(error.to_string())))?;
    Ok(bin)
}

fn no_bin(_path: &Path) -> Result<PathBuf, RecycleError> {
    Err(RecycleError::Unsupported)
}

fn listed(books: &Fixture) -> Vec<PathBuf> {
    let file = books.registry.index_file(&books.entry);
    let library = Library::open(&books.entry, &file).unwrap();
    let documents = library.documents().unwrap();
    documents.into_iter().map(|found| found.path).collect()
}

#[test]
fn a_document_plan_counts_the_documents_linking_to_it() {
    let books = Fixture::new("delete-plan");
    let a = books.write("a.md", "甲 [自己](a.md)\n");
    books.write("b.md", "[甲](a.md) [甲](a.md#x)\n");
    books.write("sub/c.md", "[甲](../a.md)\n");
    let plan = plan_delete(&books.registry, &a).unwrap();
    assert_eq!(plan.contents, None);
    assert_eq!(plan.referrers, Ok(2));
}

#[test]
fn a_folder_plan_counts_everything_inside_and_links_from_outside() {
    let books = Fixture::new("delete-folder-plan");
    books.write("notes/a.md", "[乙](sub/b.md)\n");
    books.write("notes/sub/b.md", "乙\n");
    books.write("notes/p.png", "PNG");
    books.write("notes/.git/config", "x");
    books.write("notes/.git/readme.md", "x");
    books.write("one.md", "[乙](notes/sub/b.md)\n");
    books.write("two.md", "![圖](notes/p.png)\n");
    books.write("three.md", "無關\n");
    let plan = plan_delete(&books.registry, &books.path("notes")).unwrap();
    assert_eq!(
        plan.contents,
        Some(Contents {
            documents: 2,
            others: 3,
            incomplete: false,
        })
    );
    assert_eq!(plan.referrers, Ok(2));
    fs::create_dir(books.path("empty")).unwrap();
    let empty = plan_delete(&books.registry, &books.path("empty")).unwrap();
    assert_eq!(empty.contents, Some(Contents::default()));
}

#[test]
fn deleting_updates_the_index_and_leaves_links_alone() {
    let books = Fixture::new("delete");
    let a = books.write("a.md", "甲\n");
    let b = books.write("b.md", "[甲](a.md)\n");
    books.write("notes/c.md", "丙\n");
    books.scan();
    assert_eq!(delete(&books.registry, &a, aside).unwrap(), None);
    assert!(!a.exists());
    assert_eq!(books.read("b.md"), "[甲](a.md)\n");
    delete(&books.registry, &books.path("notes"), aside).unwrap();
    assert_eq!(listed(&books), [b]);
}

#[test]
fn without_a_recycle_bin_nothing_is_deleted() {
    let books = Fixture::new("delete-refused");
    let a = books.write("notes/a.md", "甲\n");
    for path in [a.clone(), books.path("notes")] {
        let error = delete(&books.registry, &path, no_bin).unwrap_err();
        assert!(matches!(
            error,
            DeleteError::Recycle(RecycleError::Unsupported)
        ));
    }
    assert_eq!(books.read("notes/a.md"), "甲\n");
    let root = books.entry.root();
    assert!(matches!(
        delete(&books.registry, root, aside),
        Err(DeleteError::HoldsLibrary { .. })
    ));
    assert!(matches!(
        delete(&books.registry, &root.with_file_name("x.md"), aside),
        Err(DeleteError::NotInLibrary { .. })
    ));
    assert!(matches!(
        plan_delete(&books.registry, &books.path("gone.md")),
        Err(DeleteError::Read { .. })
    ));
}

#[cfg(windows)]
fn discard(recycled: &Path) {
    let name = recycled.file_name().unwrap().to_string_lossy();
    assert!(name.starts_with("$R"), "{recycled:?}");
    let note = recycled.with_file_name(name.replacen("$R", "$I", 1));
    if recycled.is_dir() {
        fs::remove_dir_all(recycled).unwrap();
    } else {
        fs::remove_file(recycled).unwrap();
    }
    fs::remove_file(note).unwrap();
}

#[cfg(windows)]
fn recycle_and_discard(path: &Path) -> Result<PathBuf, RecycleError> {
    let at = recycle(path)?;
    println!("資料夾：{}", at.display());
    assert_eq!(fs::read_to_string(at.join("sub/b.md")).unwrap(), "乙\n");
    discard(&at);
    Ok(at)
}

#[cfg(windows)]
#[test]
#[ignore = "會用到真正的資源回收筒，結束時只清掉自己放進去的那兩份"]
fn the_real_recycle_bin_takes_a_document_and_a_watched_folder() {
    let books = Fixture::new("delete-real");
    let a = books.write("回收 測試.md", "甲\r\n");
    books.write("notes/sub/b.md", "乙\n");
    let recycled = recycle(&a).unwrap();
    println!("文件：{}", recycled.display());
    assert!(!a.exists());
    assert_eq!(fs::read_to_string(&recycled).unwrap(), "甲\r\n");
    discard(&recycled);

    let folder = books.path("notes");
    let _library = Watcher::new(books.entry.root(), Depth::Recursive, |_| {}).unwrap();
    let inner = Watcher::new(&books.path("notes/sub"), Depth::Shallow, |_| {}).unwrap();
    println!(
        "監看子資料夾時：{:?}",
        recycle(&folder).map(|at| discard(&at))
    );
    assert!(folder.exists(), "監看中應該刪不掉");
    let closing = thread::spawn(move || {
        thread::sleep(Duration::from_millis(300));
        drop(inner);
    });
    delete(&books.registry, &folder, recycle_and_discard).unwrap();
    closing.join().unwrap();
    assert!(!folder.exists());
}

#[cfg(windows)]
#[test]
#[ignore = "要有能寫入的網路路徑，用環境變數 VOILE_NETWORK_DIR 指定"]
fn a_network_folder_has_no_recycle_bin_so_nothing_is_deleted() {
    let share = PathBuf::from(std::env::var_os("VOILE_NETWORK_DIR").unwrap());
    let file = share.join("voile-aq-network.md");
    fs::write(&file, "甲\n").unwrap();
    let result = recycle(&file);
    println!("網路路徑：{result:?}");
    let kept = file.exists();
    let _ = fs::remove_file(&file);
    assert!(kept);
    assert_eq!(result, Err(RecycleError::Unsupported));
}
