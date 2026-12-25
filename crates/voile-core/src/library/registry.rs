use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

use super::paths::{contains, id_of, normalize_root, relative_to};
use super::{Access, LibraryError};
use crate::draft::{config_dir, write_atomically};
use crate::language::{PathFault, localized};

const OPEN_VERSION: u32 = 1;
const RESTRICTED_VERSION: u32 = 2;
const FILE_NAME: &str = "libraries.json";
const INDEX_DIR: &str = "libraries";
const INDEX_FILE: &str = "index.sqlite";

/// 書庫識別碼：根目錄路徑（Windows 不分大小寫）的 SHA-256，也是索引資料夾的名稱。
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LibraryId(String);

impl LibraryId {
    /// 64 個小寫十六進位字元。
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for LibraryId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// 一個登錄的書庫。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LibraryEntry {
    root: PathBuf,
    id: LibraryId,
}

impl LibraryEntry {
    fn new(root: PathBuf) -> Self {
        let id = LibraryId(id_of(&root));
        Self { root, id }
    }

    /// 根目錄（絕對路徑，已整理過 `.`、`..` 與結尾的分隔符）。
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// 識別碼。
    pub fn id(&self) -> &LibraryId {
        &self.id
    }

    /// 顯示用的名稱：根目錄的資料夾名稱；根目錄是磁碟根目錄時用完整路徑。
    pub fn name(&self) -> String {
        self.root.file_name().map_or_else(
            || self.root.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        )
    }

    /// `path` 是否在這個書庫的根目錄之內（只比對路徑文字，Windows 不分大小寫）。
    pub fn contains(&self, path: &Path) -> bool {
        contains(&self.root, path)
    }

    /// `path` 相對於根目錄的路徑，以 `/` 分隔；不在書庫內時為 `None`，根目錄本身是空字串。
    pub fn relative(&self, path: &Path) -> Option<String> {
        relative_to(&self.root, path)
    }

    /// `path` 在根目錄之下是否經過捷徑（符號連結、junction），包含 `path` 自己。書庫不跟進捷徑，
    /// 經過捷徑的檔案實際上可能在別的書庫或書庫之外。不在書庫內時為 `false`。
    pub fn crosses_link(&self, path: &Path) -> bool {
        let Some(relative) = self.relative(path) else {
            return false;
        };
        let mut at = self.root.clone();
        relative.split('/').any(|part| {
            at.push(part);
            fs::symlink_metadata(&at).is_ok_and(|meta| meta.file_type().is_symlink())
        })
    }
}

pub(crate) fn library_within<'a>(
    registry: &'a Registry,
    folder: &Path,
) -> Option<&'a LibraryEntry> {
    registry
        .entries
        .iter()
        .find(|entry| contains(folder, &entry.root))
}

/// 查詢的範圍：全部書庫，或其中一個。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    /// 所有登錄的書庫。
    All,
    /// 只有這一個書庫。
    One(LibraryId),
}

/// 新的根目錄和既有書庫重疊的方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overlap {
    /// 同一個資料夾。
    Same,
    /// 新的根目錄在既有書庫之內。
    Inside,
    /// 新的根目錄包含既有書庫。
    Contains,
}

impl fmt::Display for Overlap {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Same => "已經新增過",
            Self::Inside => "在它裡面",
            Self::Contains => "包含了它",
        })
    }
}

localized! {
    Overlap {
        Same => { en: "It has already been added", ja: "すでに追加されています" },
        Inside => { en: "It's inside that library", ja: "そのライブラリの中にあります" },
        Contains => { en: "It contains that library", ja: "そのライブラリを含んでいます" },
    }
}

/// 書庫的登錄清單（設定目錄的 `libraries.json`）與各書庫索引的存放位置。
///
/// 有書庫不是可編輯時，清單檔寫成格式版本 2：只認得版本 1 的舊程式會拒絕讀取，不會忽略限制。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registry {
    dir: PathBuf,
    pub(super) entries: Vec<LibraryEntry>,
    pub(super) limits: BTreeMap<LibraryId, Access>,
}

#[derive(Serialize, Deserialize)]
struct RegistryFile {
    version: u32,
    libraries: Vec<StoredEntry>,
}

#[derive(Serialize, Deserialize)]
struct StoredEntry {
    root: PathBuf,
    #[serde(
        default,
        deserialize_with = "written_access",
        skip_serializing_if = "Option::is_none"
    )]
    access: Option<Access>,
}

fn written_access<'de, D: Deserializer<'de>>(source: D) -> Result<Option<Access>, D::Error> {
    Access::deserialize(source).map(Some)
}

impl Registry {
    /// 讀取 `dir` 下的 `libraries.json`；檔案不存在時是空的清單。索引放在 `dir\libraries\<識別碼>\`。
    pub fn load(dir: &Path) -> Result<Self, LibraryError> {
        let mut registry = Self {
            dir: dir.to_path_buf(),
            entries: Vec::new(),
            limits: BTreeMap::new(),
        };
        registry.reload()?;
        Ok(registry)
    }

    /// 讀取設定目錄（見 [`config_dir`]）下的登錄清單。
    pub fn in_config_dir() -> Result<Self, LibraryError> {
        Self::load(&config_dir().ok_or(LibraryError::NoConfigDir)?)
    }

    /// 重新讀取登錄清單（其他程式可能改過，例如 MCP 與 GUI 同時開著）。
    pub fn reload(&mut self) -> Result<(), LibraryError> {
        let file = self.file();
        let bytes = match fs::read(&file) {
            Ok(bytes) => bytes,
            Err(source) if source.kind() == io::ErrorKind::NotFound => {
                self.entries.clear();
                self.limits.clear();
                return Ok(());
            }
            Err(source) => return Err(LibraryError::Io { path: file, source }),
        };
        let corrupt = |source| LibraryError::CorruptRegistry {
            path: file.clone(),
            source,
        };
        let parsed: RegistryFile = serde_json::from_slice(&bytes).map_err(corrupt)?;
        if ![OPEN_VERSION, RESTRICTED_VERSION].contains(&parsed.version) {
            return Err(LibraryError::UnknownVersion {
                path: file,
                version: parsed.version,
            });
        }
        let unmarked = |stored: &StoredEntry| stored.access.is_none();
        if parsed.version == RESTRICTED_VERSION && parsed.libraries.iter().any(unmarked) {
            return Err(corrupt(serde_json::Error::missing_field("access")));
        }
        self.entries.clear();
        self.limits.clear();
        for stored in parsed.libraries {
            if !stored.root.is_absolute() {
                continue;
            }
            let entry = LibraryEntry::new(stored.root);
            let access = stored.access.unwrap_or_default();
            let access = access.min(self.stored_access(&entry.id));
            self.limit(&entry.id, access);
            self.entries.push(entry);
        }
        Ok(())
    }

    /// 登錄清單檔的路徑。
    pub fn file(&self) -> PathBuf {
        self.dir.join(FILE_NAME)
    }

    /// 書庫索引檔（SQLite）的路徑。
    pub fn index_file(&self, entry: &LibraryEntry) -> PathBuf {
        self.index_dir(entry).join(INDEX_FILE)
    }

    fn index_dir(&self, entry: &LibraryEntry) -> PathBuf {
        self.dir.join(INDEX_DIR).join(entry.id.as_str())
    }

    /// 登錄的書庫，依登錄順序。
    pub fn entries(&self) -> &[LibraryEntry] {
        &self.entries
    }

    /// 依識別碼取得書庫。
    pub fn get(&self, id: &LibraryId) -> Option<&LibraryEntry> {
        self.entries.iter().find(|entry| &entry.id == id)
    }

    /// 範圍內的書庫。
    pub fn select(&self, scope: &Scope) -> Vec<&LibraryEntry> {
        match scope {
            Scope::All => self.entries.iter().collect(),
            Scope::One(id) => self.get(id).into_iter().collect(),
        }
    }

    /// 包含 `path` 的書庫（根目錄不會互相包含，所以最多一個）。
    pub fn library_of(&self, path: &Path) -> Option<&LibraryEntry> {
        self.entries.iter().find(|entry| entry.contains(path))
    }

    /// 檢查 `root` 能不能登錄，回傳整理過的根目錄：必須是存在的資料夾，而且不和既有書庫重疊。
    pub fn check(&self, root: &Path) -> Result<PathBuf, LibraryError> {
        let invalid = |source| LibraryError::NotADirectory {
            path: root.to_path_buf(),
            source,
        };
        let normalized = normalize_root(root).map_err(invalid)?;
        let meta = fs::metadata(&normalized).map_err(invalid)?;
        if !meta.is_dir() {
            return Err(invalid(PathFault::NotAFolder.into()));
        }
        for entry in &self.entries {
            let overlap = match (
                contains(&entry.root, &normalized),
                contains(&normalized, &entry.root),
            ) {
                (true, true) => Overlap::Same,
                (true, false) => Overlap::Inside,
                (false, true) => Overlap::Contains,
                (false, false) => continue,
            };
            return Err(LibraryError::Overlap {
                root: normalized,
                existing: entry.clone(),
                overlap,
            });
        }
        Ok(normalized)
    }

    /// 登錄新的書庫並寫回清單檔。先重新讀取清單，避免蓋掉其他程式的修改。
    pub fn add(&mut self, root: &Path) -> Result<LibraryEntry, LibraryError> {
        self.reload()?;
        let normalized = self.check(root)?;
        let entry = LibraryEntry::new(normalized);
        self.entries.push(entry.clone());
        self.save()?;
        Ok(entry)
    }

    /// 移除書庫的登錄並寫回清單檔，回傳被移除的書庫；本來就沒有時為 `None`。索引另以
    /// [`Registry::discard_index`] 刪除。
    pub fn remove(&mut self, id: &LibraryId) -> Result<Option<LibraryEntry>, LibraryError> {
        self.reload()?;
        let Some(position) = self.entries.iter().position(|entry| &entry.id == id) else {
            return Ok(None);
        };
        let entry = self.entries.remove(position);
        if self.get(id).is_none() {
            self.limits.remove(id);
        }
        self.save()?;
        Ok(Some(entry))
    }

    /// 刪除書庫的索引資料夾（只是快取）；本來就沒有也算成功。
    pub fn discard_index(&self, entry: &LibraryEntry) -> Result<(), LibraryError> {
        let dir = self.index_dir(entry);
        match fs::remove_dir_all(&dir) {
            Err(source) if source.kind() != io::ErrorKind::NotFound => {
                Err(LibraryError::Io { path: dir, source })
            }
            _ => Ok(()),
        }
    }

    pub(super) fn save(&self) -> Result<(), LibraryError> {
        let file = self.file();
        let io_error = |source| LibraryError::Io {
            path: file.clone(),
            source,
        };
        fs::create_dir_all(&self.dir).map_err(io_error)?;
        let restricted = !self.limits.is_empty();
        let stored = RegistryFile {
            version: if restricted {
                RESTRICTED_VERSION
            } else {
                OPEN_VERSION
            },
            libraries: self
                .entries
                .iter()
                .map(|entry| StoredEntry {
                    root: entry.root.clone(),
                    access: restricted.then(|| self.stored_access(&entry.id)),
                })
                .collect(),
        };
        let json = serde_json::to_vec_pretty(&stored)
            .map_err(|error| io_error(io::Error::other(error)))?;
        write_atomically(&file, &json).map_err(io_error)
    }
}
