use std::path::{Path, PathBuf};

use yaml_rust2::{Yaml, YamlLoader};

use super::assemble::{Assembly, Source};
use super::finish::{Output, Work, absolute, check_member, finish, library_of, read};
use super::heading::relevel;
use super::map::Destination;
use super::wording::Wording;
use super::{Operation, OrganizeError, Reorganization, Role, Warning};
use crate::document::{BlockKind, LineEnding, SourceRange};
use crate::graph::{Written, link_text, same_path};
use crate::language::{Language, Localized, Reason};
use crate::library::{Metadata, Registry};
use crate::tags;

/// 合併的選項。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MergeOptions {
    /// 被併入文件的標題層級各下移一層（六級仍是六級）。第一份文件不動。
    pub demote: bool,
    /// 被併入的原檔不刪除，內容換成一行連到新位置的轉址（frontmatter 保留）。
    pub redirect: bool,
}

/// 規劃把 `paths` 依序合成一份：合併到第一份（路徑、frontmatter 保留），其他文件依序接在後面。
///
/// 被併入文件開頭（frontmatter 之後）不是標題時，自動補一個標題（frontmatter `title`，沒有時用檔名）。
/// 被併入文件的 `tags` 併入第一份的 frontmatter，其他欄位捨棄。連到被併入文件的連結改到
/// 第一份文件中對應的錨點；被併入的原檔移到資源回收筒（記一筆移動紀錄），或依選項改成轉址，
/// 轉址的說明用 `language` 寫。
pub fn plan_merge(
    registry: &Registry,
    paths: &[PathBuf],
    options: MergeOptions,
    language: Language,
) -> Result<Reorganization, OrganizeError> {
    if paths.len() < 2 {
        return Err(OrganizeError::TooFew);
    }
    let paths = paths
        .iter()
        .map(|path| absolute(path))
        .collect::<Result<Vec<_>, _>>()?;
    for (index, path) in paths.iter().enumerate() {
        if paths[..index].iter().any(|known| same_path(known, path)) {
            return Err(OrganizeError::Duplicate { path: path.clone() });
        }
    }
    let entry = library_of(registry, &paths[0])?;
    let mut sources = Vec::new();
    for path in &paths {
        check_member(&entry, path)?;
        sources.push(read(path)?);
    }
    let mut warnings = Vec::new();
    let line_ending = sources[0].line_ending();
    let mut merged = Assembly::new(&paths[0]);
    let first_text = with_tags(&sources, &mut warnings);
    merged.push(first_text, 0, SourceRange::new(0, sources[0].text.len()));
    let mut tops = Vec::new();
    for index in 1..sources.len() {
        merged.separate(line_ending);
        let top = merged.len();
        append(
            &mut merged,
            &sources,
            index,
            options,
            line_ending,
            &mut warnings,
        );
        tops.push((index, top));
    }
    let mut outputs = vec![Output {
        assembly: merged,
        base: Some(sources[0].base),
        role: Role::Absorbs(sources.len() - 1),
    }];
    let anchors: Vec<(usize, Option<String>)> = tops
        .iter()
        .map(|(index, top)| (*index, outputs[0].assembly.anchor_at(*top)))
        .collect();
    let mut deleted = Vec::new();
    for (index, anchor) in &anchors {
        if options.redirect {
            outputs.push(Output {
                assembly: redirect(&sources, *index, anchor.as_deref(), entry.root(), language),
                base: Some(sources[*index].base),
                role: Role::Redirect,
            });
        } else {
            deleted.push(*index);
        }
    }
    let first = paths[0].clone();
    let replaced: Vec<(PathBuf, Option<String>)> = anchors
        .into_iter()
        .map(|(index, anchor)| (paths[index].clone(), anchor))
        .collect();
    let work = Work {
        entry,
        operation: Operation::Merge {
            documents: sources.len(),
        },
        sources,
        outputs,
        deleted,
        warnings,
    };
    finish(registry, work, |map, _| {
        for (path, anchor) in &replaced {
            if let Some(document) = map.document_mut(path) {
                document.replaced_by = Some(Destination::new(&first, anchor.as_deref()));
            }
        }
    })
}

fn with_tags(sources: &[Source], warnings: &mut Vec<Warning>) -> String {
    let first = &sources[0].text;
    let mut wanted: Vec<String> = Vec::new();
    for source in &sources[1..] {
        wanted.extend(Metadata::parse(&source.text).tags);
    }
    if wanted.is_empty() {
        return first.clone();
    }
    match tags::add(first, &wanted) {
        Ok(retagged) => retagged.text.unwrap_or_else(|| first.clone()),
        Err(error) => {
            warnings.push(Warning::TagsNotMerged {
                reason: Reason::new(error),
            });
            first.clone()
        }
    }
}

fn append(
    merged: &mut Assembly,
    sources: &[Source],
    index: usize,
    options: MergeOptions,
    line_ending: LineEnding,
    warnings: &mut Vec<Warning>,
) {
    let source = &sources[index];
    let eol = line_ending.as_str();
    let blocks = source.document.blocks();
    let body = usize::from(
        blocks
            .first()
            .is_some_and(|block| block.kind() == BlockKind::Frontmatter),
    );
    if let Some(fields) = dropped_fields(source) {
        warnings.push(Warning::DroppedFields {
            path: source.path.clone(),
            fields,
        });
    }
    let starts_with_heading = blocks
        .get(body)
        .is_some_and(|block| matches!(block.kind(), BlockKind::Heading { .. }));
    if !starts_with_heading {
        let level = if options.demote { 2 } else { 1 };
        let title = Metadata::parse(&source.text)
            .title
            .filter(|_| has_title_field(source))
            .unwrap_or_else(|| stem(&source.path));
        let marks = "#".repeat(level);
        let separator = if body < blocks.len() {
            format!("{eol}{eol}")
        } else {
            eol.to_owned()
        };
        merged.fresh(format!("{marks} {}{separator}", title.trim()));
    }
    if body >= blocks.len() {
        return;
    }
    let shift = |level: u8| {
        if options.demote {
            (level + 1).min(6)
        } else {
            level
        }
    };
    if options.demote
        && blocks[body..]
            .iter()
            .any(|block| block.kind() == BlockKind::Heading { level: 6 })
    {
        warnings.push(Warning::LowestLevel {
            path: source.path.clone(),
        });
    }
    let text = relevel(&source.document, body..blocks.len(), shift);
    let range = SourceRange::new(
        blocks[body].range().start,
        blocks[blocks.len() - 1].range().end,
    );
    merged.push(line_ending.normalize(&text).into_owned(), index, range);
    merged.fresh(eol);
}

fn redirect(
    sources: &[Source],
    index: usize,
    anchor: Option<&str>,
    root: &Path,
    language: Language,
) -> Assembly {
    let source = &sources[index];
    let first = &sources[0];
    let eol = source.line_ending().as_str();
    let mut assembly = Assembly::new(&source.path);
    let blocks = source.document.blocks();
    match blocks.first() {
        Some(block) if block.kind() == BlockKind::Frontmatter => {
            assembly.fresh(format!("{}{eol}{eol}", &source.text[..block.range().end]));
        }
        _ if source.has_bom() => assembly.fresh("\u{feff}"),
        _ => {}
    }
    let title = Metadata::parse(&first.text)
        .title
        .unwrap_or_else(|| stem(&first.path));
    let dir = source.path.parent().unwrap_or(Path::new(""));
    let written = Written::parse("", Some(root)).with_anchor(anchor);
    let dest = written.retarget(dir, Some(root), &first.path, false);
    let link = format!("[{}]({dest})", link_text(&title));
    let notice = Wording::MergedInto { link: &link }.localized(language);
    assembly.fresh(format!("{notice}{eol}"));
    assembly
}

fn stem(path: &Path) -> String {
    path.file_stem()
        .map_or_default(|stem| stem.to_string_lossy().into_owned())
}

fn frontmatter_yaml(source: &Source) -> Option<Yaml> {
    let block = source.document.blocks().first()?;
    if block.kind() != BlockKind::Frontmatter {
        return None;
    }
    let text = &source.text[block.range().to_range()];
    let mut lines = text.lines();
    if lines.next()?.trim_end() != "---" {
        return Some(Yaml::BadValue);
    }
    let mut body: Vec<&str> = lines.collect();
    body.pop();
    Some(match YamlLoader::load_from_str(&body.join("\n")) {
        Ok(docs) => docs.into_iter().next().unwrap_or(Yaml::Null),
        Err(_) => Yaml::BadValue,
    })
}

fn has_title_field(source: &Source) -> bool {
    matches!(frontmatter_yaml(source), Some(Yaml::Hash(map)) if map.contains_key(&Yaml::String("title".to_owned())))
}

fn dropped_fields(source: &Source) -> Option<Vec<String>> {
    let fields: Vec<String> = match frontmatter_yaml(source)? {
        Yaml::Hash(map) => map
            .keys()
            .filter_map(|key| key.as_str().map(str::to_owned))
            .filter(|key| key != "tags")
            .collect(),
        Yaml::Null => Vec::new(),
        _ => vec!["frontmatter".to_owned()],
    };
    (!fields.is_empty()).then_some(fields)
}
