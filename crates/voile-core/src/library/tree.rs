use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::{fs, io};

use super::paths::{is_ignored, join, relative_key, relative_to};
use super::{FulltextReader, LibraryEntry, LibraryError, Registry};

/// 書庫檔案樹中的一個資料夾；書庫根目錄也是一個 `Folder`。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Folder {
    /// 資料夾名稱；根目錄是空字串。
    pub name: String,
    /// 絕對路徑。
    pub path: PathBuf,
    /// 子資料夾，依名稱排序（不分大小寫）。
    pub folders: Vec<Folder>,
    /// 資料夾內的文件，依名稱排序（不分大小寫）。
    pub documents: Vec<TreeDocument>,
}

/// 書庫檔案樹中的一份文件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeDocument {
    /// 檔名（含副檔名）。
    pub name: String,
    /// 絕對路徑。
    pub path: PathBuf,
}

impl Folder {
    /// 以根目錄 `root` 與文件的相對路徑（以 `/` 分隔）建立檔案樹。
    ///
    /// 只有含文件的資料夾才會出現（其他要顯示的用 [`Folder::add_folders`] 加入）；同一層的資料夾、文件各自依名稱排序（不分大小寫，相同時再比原字串）。
    pub fn build<S: AsRef<str>>(root: &Path, relatives: impl IntoIterator<Item = S>) -> Self {
        let mut tree = Self {
            path: root.to_path_buf(),
            ..Self::default()
        };
        for relative in relatives {
            tree.insert(root, relative.as_ref());
        }
        tree.sort();
        tree
    }

    fn insert(&mut self, root: &Path, relative: &str) {
        let mut parts: Vec<&str> = relative
            .split('/')
            .filter(|part| !part.is_empty())
            .collect();
        let Some(name) = parts.pop() else {
            return;
        };
        self.descend(root, &parts).documents.push(TreeDocument {
            name: name.to_owned(),
            path: join(root, relative),
        });
    }

    /// 把沒有文件也要顯示的資料夾加進檔案樹（含中間各層），重新排序。
    ///
    /// `folders` 是絕對路徑；已經在樹裡的不重複加，不在根目錄底下、或書庫不收錄的略過。不檢查磁碟。
    pub fn add_folders<P: AsRef<Path>>(&mut self, folders: impl IntoIterator<Item = P>) {
        let root = self.path.clone();
        for folder in folders {
            let Some(relative) = relative_to(&root, folder.as_ref()) else {
                continue;
            };
            if !is_ignored(&relative) {
                let parts: Vec<&str> = relative
                    .split('/')
                    .filter(|part| !part.is_empty())
                    .collect();
                self.descend(&root, &parts);
            }
        }
        self.sort();
    }

    fn descend(&mut self, root: &Path, parts: &[&str]) -> &mut Self {
        let mut folder = self;
        let mut prefix = String::new();
        for part in parts {
            if !prefix.is_empty() {
                prefix.push('/');
            }
            prefix.push_str(part);
            let children = &folder.folders;
            let existing = children
                .iter()
                .position(|child| child.name == *part)
                .or_else(|| {
                    let key = relative_key(part);
                    children
                        .iter()
                        .position(|child| relative_key(&child.name) == key)
                });
            let index = existing.unwrap_or_else(|| {
                folder.folders.push(Self {
                    name: (*part).to_owned(),
                    path: join(root, &prefix),
                    ..Self::default()
                });
                folder.folders.len() - 1
            });
            folder = &mut folder.folders[index];
        }
        folder
    }

    fn sort(&mut self) {
        self.folders.sort_by(|a, b| by_name(&a.name, &b.name));
        self.documents.sort_by(|a, b| by_name(&a.name, &b.name));
        for folder in &mut self.folders {
            folder.sort();
        }
    }

    /// 樹中所有文件的數目（含子資料夾）。
    pub fn document_count(&self) -> usize {
        self.documents.len()
            + self
                .folders
                .iter()
                .map(Folder::document_count)
                .sum::<usize>()
    }
}

fn by_name(a: &str, b: &str) -> Ordering {
    a.to_lowercase()
        .cmp(&b.to_lowercase())
        .then_with(|| a.cmp(b))
}

/// 讀取書庫索引中的所有文件，建立檔案樹；不掃描磁碟，所以只含索引收錄的文件。
///
/// 索引還沒建立時回傳 [`LibraryError::NotReady`]。
pub fn document_tree(registry: &Registry, entry: &LibraryEntry) -> Result<Folder, LibraryError> {
    let reader = FulltextReader::open(&registry.index_file(entry), entry.root())?;
    let mut statement = reader
        .connection()
        .prepare("SELECT path FROM documents")
        .map_err(|error| reader.error(error))?;
    let relatives: Vec<String> = statement
        .query_map([], |row| row.get(0))
        .map_err(|error| reader.error(error))?
        .collect::<rusqlite::Result<_>>()
        .map_err(|error| reader.error(error))?;
    Ok(Folder::build(entry.root(), relatives))
}

/// 記下的資料夾 `folders` 中，不必再記的那些：不屬於任何書庫，或已從磁碟消失。
///
/// 書庫的根目錄目前無法存取時（例如外接硬碟拔掉），無法判斷是否消失，所以不列入。
pub fn vanished_folders(registry: &Registry, folders: &[PathBuf]) -> Vec<PathBuf> {
    let vanished = |folder: &&PathBuf| match registry.library_of(folder) {
        Some(entry) => is_gone(folder) && entry.root().is_dir(),
        None => true,
    };
    folders.iter().filter(vanished).cloned().collect()
}

fn is_gone(folder: &Path) -> bool {
    match fs::metadata(folder) {
        Ok(metadata) => !metadata.is_dir(),
        Err(error) => matches!(
            error.kind(),
            io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
        ),
    }
}
