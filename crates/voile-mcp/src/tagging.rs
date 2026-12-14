use std::collections::HashMap;
use std::path::Path;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::libraries;

#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
pub(crate) struct ListTagsParams {
    #[schemars(description = "只看這個書庫：名稱（資料夾名稱）或根目錄路徑；不填時看全部書庫")]
    #[serde(default)]
    pub(crate) library: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct TagList {
    #[schemars(description = "所有標籤，依使用的文件數由多到少，同數依名稱")]
    pub(crate) tags: Vec<TagCount>,
    #[schemars(description = "無法讀取或無法更新索引的書庫與原因")]
    pub(crate) problems: Vec<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub(crate) struct TagCount {
    #[schemars(description = "標籤")]
    pub(crate) tag: String,
    #[schemars(description = "有這個標籤的文件數")]
    pub(crate) documents: usize,
}

pub(crate) fn list_tags(config: &Path, params: &ListTagsParams) -> Result<TagList, String> {
    let registry = libraries::load(config)?;
    let scope = libraries::scope(&registry, params.library.as_deref())?;
    let mut problems = Vec::new();
    let mut counts: HashMap<String, usize> = HashMap::new();
    for entry in registry.select(&scope) {
        let Some(library) = libraries::open(&registry, entry, &mut problems) else {
            continue;
        };
        match library.documents() {
            Ok(documents) => {
                for tag in documents.into_iter().flat_map(|document| document.tags) {
                    *counts.entry(tag).or_default() += 1;
                }
            }
            Err(error) => problems.push(format!("書庫「{}」：{error}", entry.name())),
        }
    }
    let mut tags: Vec<TagCount> = counts
        .into_iter()
        .map(|(tag, documents)| TagCount { tag, documents })
        .collect();
    tags.sort_by(|a, b| {
        b.documents
            .cmp(&a.documents)
            .then_with(|| a.tag.cmp(&b.tag))
    });
    Ok(TagList { tags, problems })
}

#[cfg(test)]
mod tests {
    use super::{ListTagsParams, TagCount, list_tags};
    use crate::fixture::{Fixture, write_under};

    fn count(tag: &str, documents: usize) -> TagCount {
        TagCount {
            tag: tag.to_owned(),
            documents,
        }
    }

    #[test]
    fn counts_documents_per_tag_across_libraries() {
        let mut fixture = Fixture::new("tags");
        fixture.write("a.md", "---\ntags: [rust, 筆記]\n---\n");
        fixture.write("b.md", "---\ntags:\n  - rust\n  - '#idea'\n---\n");
        fixture.write("c.md", "沒有標籤\n");
        let other = fixture.add_library("tags-other", "other");
        write_under(other.root(), "d.md", "---\ntags: 筆記, idea\n---\n");
        let all = list_tags(fixture.config(), &ListTagsParams::default()).unwrap();
        assert_eq!(
            all.tags,
            [count("idea", 2), count("rust", 2), count("筆記", 2)]
        );
        let one = ListTagsParams {
            library: Some("books".to_owned()),
        };
        let books = list_tags(fixture.config(), &one).unwrap();
        assert_eq!(
            books.tags,
            [count("rust", 2), count("idea", 1), count("筆記", 1)]
        );
        assert_eq!(books.problems, Vec::<String>::new());
    }
}
