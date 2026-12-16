use yaml_rust2::{Yaml, YamlLoader};

use crate::document::{BlockKind, Document};

const YAML_FENCE: &str = "---";

/// 從文件內容取出、要放進索引的資訊。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Metadata {
    /// frontmatter 的 `title`，沒有時是第一個一級標題的文字；都沒有時為 `None`。
    pub title: Option<String>,
    /// frontmatter 的 `tags`，依原本順序、去掉開頭的 `#` 與重複（不分大小寫，保留第一次出現的寫法）。
    pub tags: Vec<String>,
    /// 是否已歸檔：frontmatter 的 `archived` 是 YAML 布林 `true`。
    pub archived: bool,
}

impl Metadata {
    /// 解析 Markdown 原始文字。frontmatter 不是有效的 YAML 時當成沒有 frontmatter，不回傳錯誤。
    ///
    /// `tags` 可以寫成行內清單（`[a, b]`）、區塊清單（`- a`），或以逗號分隔的字串。
    pub fn parse(source: &str) -> Self {
        let document = Document::new(source);
        let mut frontmatter = None;
        let mut heading = None;
        for block in document.blocks() {
            match block.kind() {
                BlockKind::Frontmatter => {
                    frontmatter = Some(&source[block.range().to_range()]);
                }
                BlockKind::Heading { level: 1 } => {
                    heading = block.heading_text().map(str::trim).map(str::to_owned);
                    break;
                }
                _ => {}
            }
        }
        let yaml = frontmatter.and_then(parse_yaml).unwrap_or(Yaml::Null);
        let title = scalar(&yaml["title"])
            .filter(|title| !title.is_empty())
            .or(heading.filter(|heading| !heading.is_empty()));
        Self {
            title,
            tags: tags(&yaml["tags"]),
            archived: is_archived(&yaml),
        }
    }
}

const ARCHIVED_KEY: &str = "archived";

fn is_archived(yaml: &Yaml) -> bool {
    matches!(yaml[ARCHIVED_KEY], Yaml::Boolean(true))
}

fn parse_yaml(block: &str) -> Option<Yaml> {
    let mut lines = block.lines();
    if lines.next()?.trim_end() != YAML_FENCE {
        return None;
    }
    let body: Vec<&str> = lines.collect();
    let body = match body.split_last() {
        Some((_, rest)) => rest.join("\n"),
        None => String::new(),
    };
    YamlLoader::load_from_str(&body).ok()?.into_iter().next()
}

fn scalar(value: &Yaml) -> Option<String> {
    let text = match value {
        Yaml::String(text) | Yaml::Real(text) => text.trim().to_owned(),
        Yaml::Integer(number) => number.to_string(),
        Yaml::Boolean(flag) => flag.to_string(),
        _ => return None,
    };
    Some(text)
}

fn tags(value: &Yaml) -> Vec<String> {
    let raw: Vec<String> = match value {
        Yaml::Array(items) => items.iter().filter_map(scalar).collect(),
        Yaml::String(text) => text.split(',').map(str::to_owned).collect(),
        other => scalar(other).into_iter().collect(),
    };
    let mut result: Vec<String> = Vec::new();
    for tag in raw.iter().filter_map(|tag| clean_tag(tag)) {
        if !result.iter().any(|known| same_tag(known, &tag)) {
            result.push(tag);
        }
    }
    result
}

pub(crate) fn list_item_tag(value: &Yaml) -> Option<String> {
    scalar(value).and_then(|text| clean_tag(&text))
}

pub(crate) fn clean_tag(raw: &str) -> Option<String> {
    let tag = raw.trim().trim_start_matches('#').trim();
    (!tag.is_empty()).then(|| tag.to_owned())
}

/// 標籤的比對鍵：不分大小寫（Unicode 小寫）。兩個標籤的鍵相同就是同一個標籤。
pub fn tag_key(tag: &str) -> String {
    tag.to_lowercase()
}

pub(crate) fn same_tag(a: &str, b: &str) -> bool {
    tag_key(a) == tag_key(b)
}

/// 標籤 `tag` 是否符合篩選 `filter`：同一個標籤，或是它的下層標籤（篩選 `a` 符合 `a/b`）。
pub fn tag_matches(tag: &str, filter: &str) -> bool {
    let (tag, filter) = (tag_key(tag), tag_key(filter));
    tag.strip_prefix(filter.as_str())
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}
