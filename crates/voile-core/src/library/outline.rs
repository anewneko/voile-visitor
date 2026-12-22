use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::paths::{join, relative_key};
use super::{Folder, FulltextReader, LibraryEntry, LibraryError, Registry};
use crate::search::terms;

/// 大綱中的一個標題。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutlineHeading {
    /// 標題層級，1～6。
    pub level: u8,
    /// 標題的純文字（去掉 `#`、強調、連結等標記）。
    pub text: String,
    /// 錨點（不含 `#`），和文件頁面跳到標題時用的相同。
    pub anchor: String,
    /// 上層標題在 [`OutlineDocument::headings`] 中的位置：之前最近、層級比它小的標題；沒有時為 `None`。
    pub parent: Option<usize>,
}

/// 大綱中的一份文件與它的標題。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutlineDocument {
    /// 絕對路徑。
    pub path: PathBuf,
    /// 相對於書庫根目錄的路徑，以 `/` 分隔。
    pub relative: String,
    /// frontmatter 的 `title` 或第一個一級標題；都沒有時為 `None`。
    pub title: Option<String>,
    /// 是否已歸檔。
    pub archived: bool,
    /// 文件中的標題，依原文順序。
    pub headings: Vec<OutlineHeading>,
}

impl OutlineDocument {
    /// 顯示用的名稱：[`OutlineDocument::title`]，沒有時用不含副檔名的檔名。
    pub fn display_title(&self) -> String {
        self.title.clone().unwrap_or_else(|| {
            self.path.file_stem().map_or_else(
                || self.relative.clone(),
                |stem| stem.to_string_lossy().into_owned(),
            )
        })
    }

    /// 標題 `index` 底下是否有下層標題。
    pub fn has_children(&self, index: usize) -> bool {
        match (self.headings.get(index), self.headings.get(index + 1)) {
            (Some(heading), Some(next)) => next.level > heading.level,
            _ => false,
        }
    }

    /// 標題 `index` 的所有上層標題，由近到遠。
    pub fn ancestors(&self, index: usize) -> impl Iterator<Item = usize> + '_ {
        let first = self.headings.get(index).and_then(|heading| heading.parent);
        std::iter::successors(first, |&parent| self.headings[parent].parent)
    }

    fn names(&self) -> [String; 2] {
        let file = self
            .path
            .file_name()
            .map(|name| name.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        [self.display_title().to_lowercase(), file]
    }
}

/// 大綱篩選後要顯示的一份文件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutlineMatch {
    /// 文件在大綱清單中的位置。
    pub document: usize,
    /// 要顯示的標題在 [`OutlineDocument::headings`] 中的位置，依原文順序。
    pub headings: Vec<usize>,
}

/// 讀取書庫索引，列出資料夾 `folder`（含子資料夾）中的文件與它們的標題；不讀磁碟上的文件。
///
/// 文件依檔案樹的順序（每一層資料夾在前、文件在後，各自依名稱排序），已歸檔的也列出。
/// `folder` 不在書庫內或沒有文件時回傳空清單；索引還沒建立時回傳 [`LibraryError::NotReady`]。
pub fn outline(
    registry: &Registry,
    entry: &LibraryEntry,
    folder: &Path,
) -> Result<Vec<OutlineDocument>, LibraryError> {
    let Some(prefix) = entry.relative(folder) else {
        return Ok(Vec::new());
    };
    let reader = FulltextReader::open(&registry.index_file(entry), entry.root())?;
    let mut documents = read_documents(&reader, entry.root(), &prefix)?;
    let mut headings = read_headings(&reader)?;
    let tree = Folder::build(
        entry.root(),
        documents.values().map(|(_, document)| &document.relative),
    );
    let Some(node) = descend(&tree, &prefix) else {
        return Ok(Vec::new());
    };
    let mut ordered = Vec::new();
    flatten(node, &mut |path| {
        if let Some((id, mut document)) = documents.remove(path) {
            document.headings = headings.remove(&id).unwrap_or_default();
            ordered.push(document);
        }
    });
    Ok(ordered)
}

/// 依篩選文字與「包含已歸檔」選出要顯示的文件與標題。
///
/// 篩選文字以空白分開成詞（規則同 [`terms`]），不分大小寫。文件名稱（標題或檔名）含所有的詞時，
/// 整份文件與全部標題都顯示；否則顯示每個詞都出現在標題文字或文件名稱中的標題，連同它的上層標題；
/// 沒有這種標題的文件不顯示。篩選文字是空的時顯示全部。
pub fn filter_outline(
    documents: &[OutlineDocument],
    filter: &str,
    include_archived: bool,
) -> Vec<OutlineMatch> {
    let words: Vec<String> = terms(filter).iter().map(|t| t.to_lowercase()).collect();
    documents
        .iter()
        .enumerate()
        .filter(|(_, document)| include_archived || !document.archived)
        .filter_map(|(index, document)| {
            let headings = matching_headings(document, &words)?;
            Some(OutlineMatch {
                document: index,
                headings,
            })
        })
        .collect()
}

fn matching_headings(document: &OutlineDocument, words: &[String]) -> Option<Vec<usize>> {
    let names = document.names();
    let in_names = |word: &String| names.iter().any(|name| name.contains(word.as_str()));
    if words.iter().all(in_names) {
        return Some((0..document.headings.len()).collect());
    }
    let mut shown = vec![false; document.headings.len()];
    for (index, heading) in document.headings.iter().enumerate() {
        let text = heading.text.to_lowercase();
        if words
            .iter()
            .all(|word| text.contains(word.as_str()) || in_names(word))
        {
            shown[index] = true;
            for ancestor in document.ancestors(index) {
                shown[ancestor] = true;
            }
        }
    }
    let headings: Vec<usize> = (0..shown.len()).filter(|&index| shown[index]).collect();
    (!headings.is_empty()).then_some(headings)
}

type Indexed = HashMap<PathBuf, (i64, OutlineDocument)>;

fn read_documents(
    reader: &FulltextReader,
    root: &Path,
    prefix: &str,
) -> Result<Indexed, LibraryError> {
    let within = relative_key(prefix);
    let mut statement = reader
        .connection()
        .prepare("SELECT id, path, title, archived FROM documents")
        .map_err(|error| reader.error(error))?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, bool>(3)?,
            ))
        })
        .map_err(|error| reader.error(error))?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|error| reader.error(error))?;
    Ok(rows
        .into_iter()
        .filter(|(_, relative, _, _)| is_within(&within, &relative_key(relative)))
        .map(|(id, relative, title, archived)| {
            let path = join(root, &relative);
            let document = OutlineDocument {
                path: path.clone(),
                relative,
                title,
                archived,
                headings: Vec::new(),
            };
            (path, (id, document))
        })
        .collect())
}

fn is_within(prefix: &str, key: &str) -> bool {
    prefix.is_empty()
        || key
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn read_headings(
    reader: &FulltextReader,
) -> Result<HashMap<i64, Vec<OutlineHeading>>, LibraryError> {
    let mut statement = reader
        .connection()
        .prepare("SELECT document, name, level, text FROM anchors ORDER BY document, position")
        .map_err(|error| reader.error(error))?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, u8>(2)?,
                row.get::<_, String>(3)?,
            ))
        })
        .map_err(|error| reader.error(error))?;
    let mut grouped: HashMap<i64, Vec<OutlineHeading>> = HashMap::new();
    for row in rows {
        let (document, anchor, level, text) = row.map_err(|error| reader.error(error))?;
        let headings = grouped.entry(document).or_default();
        let parent = parent_of(headings, level);
        headings.push(OutlineHeading {
            level,
            text,
            anchor,
            parent,
        });
    }
    Ok(grouped)
}

fn parent_of(headings: &[OutlineHeading], level: u8) -> Option<usize> {
    let mut candidate = headings.len().checked_sub(1);
    while let Some(index) = candidate {
        if headings[index].level < level {
            return Some(index);
        }
        candidate = headings[index].parent;
    }
    None
}

fn descend<'a>(tree: &'a Folder, prefix: &str) -> Option<&'a Folder> {
    prefix
        .split('/')
        .filter(|part| !part.is_empty())
        .try_fold(tree, |folder, part| {
            let key = relative_key(part);
            folder
                .folders
                .iter()
                .find(|child| relative_key(&child.name) == key)
        })
}

fn flatten(folder: &Folder, visit: &mut impl FnMut(&Path)) {
    for child in &folder.folders {
        flatten(child, visit);
    }
    for document in &folder.documents {
        visit(&document.path);
    }
}
