use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::libraries;
use crate::options::Options;

#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
pub(crate) struct ListTagsParams {
    #[schemars(description = "只看這個書庫：名稱（資料夾名稱）或根目錄路徑；不填時看全部書庫")]
    #[serde(default)]
    pub(crate) library: Option<String>,
    #[schemars(description = "也計入已歸檔的文件；預設不計")]
    #[serde(default)]
    pub(crate) include_archived: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct TagList {
    #[schemars(
        description = "所有標籤（不分大小寫，同一個標籤有多種寫法時取最常用的），依文件數由多到少，同數依名稱"
    )]
    pub(crate) tags: Vec<TagCount>,
    #[schemars(description = "無法讀取或無法更新索引的書庫與原因")]
    pub(crate) problems: Vec<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub(crate) struct TagCount {
    #[schemars(description = "標籤")]
    pub(crate) tag: String,
    #[schemars(description = "有這個標籤或其下層標籤（標籤/…）的文件數")]
    pub(crate) documents: usize,
}

pub(crate) fn list_tags(options: &Options, params: &ListTagsParams) -> Result<TagList, String> {
    let registry = libraries::load(options)?;
    let scope = libraries::scope(&registry, params.library.as_deref())?;
    let mut problems = Vec::new();
    libraries::refresh(&registry, &scope, &mut problems);
    let listed = voile_core::tags::list_tags(&registry, &scope, params.include_archived);
    problems.extend(
        listed
            .problems
            .into_iter()
            .map(|(entry, problem)| format!("書庫「{}」：{problem}", entry.name())),
    );
    let mut tags: Vec<TagCount> = listed
        .tags
        .into_iter()
        .map(|tag| TagCount {
            tag: tag.name,
            documents: tag.documents,
        })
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
        let all = list_tags(fixture.options(), &ListTagsParams::default()).unwrap();
        assert_eq!(
            all.tags,
            [count("idea", 2), count("rust", 2), count("筆記", 2)]
        );
        let one = ListTagsParams {
            library: Some("books".to_owned()),
            ..ListTagsParams::default()
        };
        let books = list_tags(fixture.options(), &one).unwrap();
        assert_eq!(
            books.tags,
            [count("rust", 2), count("idea", 1), count("筆記", 1)]
        );
        assert_eq!(books.problems, Vec::<String>::new());
    }

    #[test]
    fn archived_books_and_case_variants_are_counted_by_the_core_rules() {
        let fixture = Fixture::new("tags-rules");
        fixture.write("a.md", "---\ntags: [Rust/async]\n---\n");
        fixture.write("b.md", "---\ntags: [rust]\n---\n");
        fixture.write("c.md", "---\ntags: [rust]\narchived: true\n---\n");
        let listed = list_tags(fixture.options(), &ListTagsParams::default()).unwrap();
        assert_eq!(listed.tags, [count("rust", 2), count("Rust/async", 1)]);
        let all = ListTagsParams {
            include_archived: true,
            ..ListTagsParams::default()
        };
        let listed = list_tags(fixture.options(), &all).unwrap();
        assert_eq!(listed.tags[0], count("rust", 3));
    }
}
