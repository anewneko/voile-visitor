use std::cmp::Ordering;
use std::path::{Path, PathBuf};

use super::paths::join;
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
    /// 只有含文件的資料夾才會出現；同一層的資料夾、文件各自依名稱排序（不分大小寫，相同時再比原字串）。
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
        let mut folder = self;
        let mut prefix = String::new();
        for part in parts {
            if !prefix.is_empty() {
                prefix.push('/');
            }
            prefix.push_str(part);
            let index = match folder.folders.iter().position(|child| child.name == part) {
                Some(index) => index,
                None => {
                    folder.folders.push(Self {
                        name: part.to_owned(),
                        path: join(root, &prefix),
                        ..Self::default()
                    });
                    folder.folders.len() - 1
                }
            };
            folder = &mut folder.folders[index];
        }
        folder.documents.push(TreeDocument {
            name: name.to_owned(),
            path: join(root, relative),
        });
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
