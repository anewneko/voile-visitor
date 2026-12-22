use std::ops::Range;
use std::path::{Path, PathBuf};

use super::assemble::{Assembly, Source};
use super::finish::{Output, Work, absolute, check_member, check_new, finish, library_of, read};
use super::heading::{level_of, relevel, section};
use super::map::Destination;
use super::names::{file_name_for, unique_path};
use super::refs::dangling;
use super::{Operation, OrganizeError, Reorganization, Role, Warning};
use crate::document::{Document, SourceRange};
use crate::graph::{Written, same_path};
use crate::library::{Registry, path_key};
use crate::link::anchors;

/// 拆分出來的一節。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitSection {
    /// 標題區塊的序號。
    pub heading: usize,
    /// 這一節的區塊範圍（含標題與子標題）。
    pub blocks: Range<usize>,
    /// 標題文字。
    pub title: String,
}

/// 依第 `level` 層標題拆分時的各節：每個該層標題到下一個同層或更高層標題之前。
pub fn split_sections(document: &Document, level: u8) -> Vec<SplitSection> {
    (0..document.blocks().len())
        .filter(|&block| level_of(document, block) == Some(level))
        .map(|heading| SplitSection {
            heading,
            blocks: section(document, heading),
            title: document.blocks()[heading]
                .heading_text()
                .unwrap_or_default()
                .trim()
                .to_owned(),
        })
        .collect()
}

/// 拆分出的新檔預設的路徑：放在和原檔同名的子資料夾（`筆記.md` → `筆記/安裝.md`），
/// 檔名用標題文字（見 [`file_name_for`]），和既有檔案或彼此同名時加序號。
pub fn default_split_paths(source: &Path, sections: &[SplitSection]) -> Vec<PathBuf> {
    let stem = source.file_stem().map_or_else(
        || "未命名".to_owned(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    let dir = source.parent().unwrap_or(Path::new("")).join(stem);
    let mut paths: Vec<PathBuf> = Vec::new();
    for section in sections {
        let path = unique_path(&dir, &file_name_for(&section.title), &paths);
        paths.push(path);
    }
    paths
}

/// 規劃把 `source` 依第 `level` 層標題拆成多份，第 i 節寫到 `paths[i]`（必須還不存在）。
///
/// 原檔保留第一節之前的內容與更高層的標題，被拆走的各節換成連到新檔的清單；新檔的標題層級
/// 整節提升到以一級標題開頭，換行格式與 BOM 沿用原檔，不複製 frontmatter。
pub fn plan_split(
    registry: &Registry,
    source: &Path,
    level: u8,
    paths: &[PathBuf],
) -> Result<Reorganization, OrganizeError> {
    let source_path = absolute(source)?;
    let entry = library_of(registry, &source_path)?;
    check_member(&entry, &source_path)?;
    let origin = read(&source_path)?;
    let sections = split_sections(&origin.document, level);
    if sections.is_empty() {
        return Err(OrganizeError::NoSections { level });
    }
    let paths = paths
        .iter()
        .map(|path| absolute(path))
        .collect::<Result<Vec<_>, _>>()?;
    check_names(&source_path, &paths, sections.len())?;
    for path in &paths {
        check_new(&entry, path)?;
    }
    let mut outputs = Vec::new();
    let mut warnings = Vec::new();
    let mut labels: Vec<String> = Vec::new();
    for (section, path) in sections.iter().zip(&paths) {
        let (assembly, range) = new_file(&origin, section, level, path);
        for label in dangling(&origin.document, range) {
            if !labels.contains(&label) {
                labels.push(label);
            }
        }
        outputs.push(Output {
            assembly,
            base: None,
            role: Role::Created,
        });
    }
    if !labels.is_empty() {
        warnings.push(Warning::Dangling {
            path: source_path.clone(),
            labels,
        });
    }
    outputs.push(Output {
        assembly: listing(&origin, &sections, &paths, entry.root()),
        base: Some(origin.base),
        role: Role::Lists(sections.len()),
    });
    let names = anchors(&origin.document);
    let tops: Vec<(String, PathBuf)> = sections
        .iter()
        .zip(&paths)
        .filter_map(|(section, path)| {
            let anchor = names
                .iter()
                .find(|anchor| anchor.block == section.heading)?;
            Some((anchor.name.clone(), path.clone()))
        })
        .collect();
    let work = Work {
        entry,
        operation: Operation::Split {
            sections: sections.len(),
        },
        sources: vec![origin],
        outputs,
        deleted: Vec::new(),
        warnings,
    };
    finish(registry, work, |map, _| {
        if let Some(document) = map.document_mut(&source_path) {
            for (name, destination) in &mut document.headings {
                if let Some((_, path)) = tops.iter().find(|(top, _)| top == name) {
                    *destination = Destination::new(path, None);
                }
            }
        }
    })
}

fn check_names(source: &Path, paths: &[PathBuf], count: usize) -> Result<(), OrganizeError> {
    let mut keys: Vec<String> = paths.iter().map(|path| path_key(path)).collect();
    keys.sort();
    keys.dedup();
    let clash = paths.iter().any(|path| same_path(path, source));
    if paths.len() != count || keys.len() != count || clash {
        return Err(OrganizeError::BadNames);
    }
    Ok(())
}

fn new_file(
    origin: &Source,
    section: &SplitSection,
    level: u8,
    path: &Path,
) -> (Assembly, SourceRange) {
    let blocks = origin.document.blocks();
    let range = SourceRange::new(
        blocks[section.heading].range().start,
        blocks[section.blocks.end - 1].range().end,
    );
    let shift = level - 1;
    let text = relevel(&origin.document, section.blocks.clone(), |old| {
        old.saturating_sub(shift).max(1)
    });
    let line_ending = origin.line_ending();
    let mut assembly = Assembly::new(path);
    if origin.has_bom() {
        assembly.fresh("\u{feff}");
    }
    assembly.push(line_ending.normalize(&text).into_owned(), 0, range);
    assembly.fresh(line_ending.as_str());
    (assembly, range)
}

fn listing(origin: &Source, sections: &[SplitSection], paths: &[PathBuf], root: &Path) -> Assembly {
    let blocks = origin.document.blocks();
    let eol = origin.line_ending().as_str();
    let text = &origin.text;
    let start_of = |block: usize| {
        blocks
            .get(block)
            .map_or(text.len(), |found| found.range().start)
    };
    let mut assembly = Assembly::new(&origin.path);
    assembly.kept(0, text, SourceRange::new(0, start_of(sections[0].heading)));
    let dir = origin.path.parent().unwrap_or(Path::new(""));
    let mut index = 0;
    while index < sections.len() {
        let mut items = Vec::new();
        loop {
            items.push(item(&sections[index].title, dir, &paths[index], root));
            let end = sections[index].blocks.end;
            index += 1;
            if index >= sections.len() || sections[index].heading != end {
                break;
            }
        }
        let kept_start = sections[index - 1].blocks.end;
        let kept_end = sections
            .get(index)
            .map_or(blocks.len(), |next| next.heading);
        let list = items.join(eol);
        if kept_start >= kept_end {
            assembly.fresh(format!("{list}{eol}"));
            continue;
        }
        assembly.fresh(format!("{list}{eol}{eol}"));
        let kept = SourceRange::new(start_of(kept_start), start_of(kept_end));
        assembly.kept(0, text, kept);
        if index < sections.len() {
            assembly.separate(origin.line_ending());
        }
    }
    assembly
}

fn item(title: &str, dir: &Path, path: &Path, root: &Path) -> String {
    let mut escaped = String::with_capacity(title.len());
    for c in title.chars() {
        if matches!(c, '[' | ']' | '\\') {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    let dest = Written::parse("", Some(root)).retarget(dir, Some(root), path, false);
    format!("- [{escaped}]({dest})")
}
