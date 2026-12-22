use std::ops::Range;
use std::path::{Path, PathBuf};

use super::assemble::{Assembly, Source};
use super::finish::{Output, Work, absolute, check_member, check_new, finish, library_of, read};
use super::refs::dangling;
use super::{Operation, OrganizeError, Reorganization, Role, Warning, heading};
use crate::document::{BlockKind, LineEnding, SourceRange};
use crate::graph::same_path;
use crate::library::Registry;
use crate::link::anchors;

/// 搬移的目標文件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// 書庫內既有的文件，插在 `at` 的位置。
    Existing {
        /// 文件路徑。
        path: PathBuf,
        /// 插入的位置。
        at: Insertion,
    },
    /// 建立新文件（必須還不存在）。
    New(PathBuf),
}

/// 插入目標文件的位置。標題以它在文件中的順序（第幾個標題，從 0 起算）指定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Insertion {
    /// 文件開頭（frontmatter 之後、第一個區塊之前）。
    Start,
    /// 文件結尾。
    End,
    /// 緊接在第 n 個標題之後，成為那一節的第一段。
    AfterHeading(usize),
    /// 第 n 個標題那一節的最後（下一個同層或更高層標題之前）。
    SectionEnd(usize),
}

/// 規劃把 `source` 的第 `blocks` 個區塊（[`crate::document::Document::blocks`] 的序號）搬到 `target`。
/// 不修改任何檔案，只會先更新索引（掃描書庫）。frontmatter 自動排除。
pub fn plan_move_blocks(
    registry: &Registry,
    source: &Path,
    blocks: Range<usize>,
    target: &Target,
) -> Result<Reorganization, OrganizeError> {
    let source_path = absolute(source)?;
    let entry = library_of(registry, &source_path)?;
    check_member(&entry, &source_path)?;
    let origin = read(&source_path)?;
    let blocks = movable(&origin, blocks)?;
    let (target_path, at) = match target {
        Target::Existing { path, at } => (absolute(path)?, Some(*at)),
        Target::New(path) => (absolute(path)?, None),
    };
    if same_path(&source_path, &target_path) {
        return Err(OrganizeError::SameDocument);
    }
    let all = origin.document.blocks();
    let moved = SourceRange::new(
        all[blocks.start].range().start,
        all[blocks.end - 1].range().end,
    );
    let mut sources = vec![origin];
    let (destination, base, role) = if let Some(at) = at {
        check_member(&entry, &target_path)?;
        let existing = read(&target_path)?;
        let offset = insertion_offset(&existing, at)?;
        let base = existing.base;
        sources.push(existing);
        (Some(offset), Some(base), Role::Receives(blocks.len()))
    } else {
        check_new(&entry, &target_path)?;
        (None, None, Role::Created)
    };
    let line_ending = sources
        .get(1)
        .map_or_else(|| sources[0].line_ending(), Source::line_ending);
    let text = line_ending
        .normalize(&sources[0].text[moved.to_range()])
        .into_owned();
    let mut receiving = Assembly::new(&target_path);
    if let Some(offset) = destination {
        insert(
            &mut receiving,
            &sources[1],
            1,
            offset,
            text,
            moved,
            line_ending,
        );
    } else {
        receiving.push(text, 0, moved);
        receiving.fresh(line_ending.as_str());
    }
    let giving = remove(&sources[0], &blocks);
    let mut warnings = Vec::new();
    let labels = dangling(&sources[0].document, moved);
    if !labels.is_empty() {
        warnings.push(Warning::Dangling {
            path: source_path.clone(),
            labels,
        });
    }
    let source_base = sources[0].base;
    let work = Work {
        entry,
        operation: Operation::Move {
            blocks: blocks.len(),
        },
        sources,
        outputs: vec![
            Output {
                assembly: receiving,
                base,
                role,
            },
            Output {
                assembly: giving,
                base: Some(source_base),
                role: Role::Gives(blocks.len()),
            },
        ],
        deleted: Vec::new(),
        warnings,
    };
    finish(registry, work, |_, _| {})
}

fn movable(source: &Source, blocks: Range<usize>) -> Result<Range<usize>, OrganizeError> {
    let all = source.document.blocks();
    let end = blocks.end.min(all.len());
    let start = match all.first() {
        Some(block) if block.kind() == BlockKind::Frontmatter => blocks.start.max(1),
        _ => blocks.start,
    };
    if start >= end {
        return Err(OrganizeError::NothingToMove);
    }
    Ok(start..end)
}

fn insertion_offset(target: &Source, at: Insertion) -> Result<usize, OrganizeError> {
    let document = &target.document;
    let blocks = document.blocks();
    let start_of = |block: usize| {
        blocks
            .get(block)
            .map_or(target.text.len(), |found| found.range().start)
    };
    let heading = |nth: usize| {
        anchors(document)
            .get(nth)
            .map(|anchor| anchor.block)
            .ok_or(OrganizeError::NoSuchHeading)
    };
    Ok(match at {
        Insertion::Start => target.content_start().unwrap_or(target.text.len()),
        Insertion::End => target.text.len(),
        Insertion::AfterHeading(nth) => start_of(heading(nth)? + 1),
        Insertion::SectionEnd(nth) => start_of(heading::section(document, heading(nth)?).end),
    })
}

fn insert(
    assembly: &mut Assembly,
    target: &Source,
    index: usize,
    offset: usize,
    text: String,
    moved: SourceRange,
    line_ending: LineEnding,
) {
    let eol = line_ending.as_str();
    assembly.kept(index, &target.text, SourceRange::new(0, offset));
    assembly.separate(line_ending);
    assembly.push(text, 0, moved);
    let after = SourceRange::new(offset, target.text.len());
    if target.text[after.to_range()].trim().is_empty() {
        assembly.fresh(eol);
        return;
    }
    assembly.fresh(format!("{eol}{eol}"));
    assembly.kept(index, &target.text, after);
}

fn remove(source: &Source, blocks: &Range<usize>) -> Assembly {
    let all = source.document.blocks();
    let mut assembly = Assembly::new(&source.path);
    let first = all[blocks.start].range().start;
    if let Some(next) = all.get(blocks.end) {
        assembly.kept(0, &source.text, SourceRange::new(0, first));
        let rest = SourceRange::new(next.range().start, source.text.len());
        assembly.kept(0, &source.text, rest);
    } else {
        let cut = blocks
            .start
            .checked_sub(1)
            .map_or(first, |previous| all[previous].range().end);
        assembly.kept(0, &source.text, SourceRange::new(0, cut));
        let tail = SourceRange::new(all[blocks.end - 1].range().end, source.text.len());
        assembly.kept(0, &source.text, tail);
    }
    assembly
}
