use std::path::{Path, PathBuf};

use pulldown_cmark::{Event, Parser};

use super::{at, root};
use crate::document::Document;
use crate::graph::{links, markdown_link};
use crate::link::LinkTarget;
use crate::privacy::private_spans;

fn link_of(path: &Path, source: &str) -> String {
    markdown_link(path, Some(&Document::new(source)), Some(&root()))
}

fn opens(link: &str, base: &Path, library: Option<&Path>, existing: &[&Path]) -> PathBuf {
    let dest = links(&Document::new(link))[0].dest.clone();
    let target = LinkTarget::resolve_in_with(&dest, base, library, |path| existing.contains(&path));
    match target {
        LinkTarget::File { path, anchor: None } => path,
        other => panic!("{link} 應指向檔案：{other:?}"),
    }
}

fn shown(link: &str) -> String {
    Parser::new(link)
        .filter_map(|event| match event {
            Event::Text(text) | Event::Code(text) => Some(text.into_string()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_title_prefers_frontmatter_then_headings_then_the_file_name() {
    let path = at("筆記/a.md");
    let cases = [
        ("---\ntitle: 前言標題\n---\n# 一級\n", "前言標題"),
        ("## 二級\n\n# 一級\n", "一級"),
        ("內文\n\n## 二級\n\n### 三級\n", "二級"),
        ("沒有標題\n", "a"),
        ("---\ntitle: \"\"\n---\n#\n", "a"),
        ("---\ntitle: |\n  兩行\n  標題\n---\n", "兩行 標題"),
    ];
    for (source, title) in cases {
        assert_eq!(link_of(&path, source), format!("[{title}](/筆記/a.md)"));
    }
    assert_eq!(markdown_link(&path, None, Some(&root())), "[a](/筆記/a.md)");
}

#[test]
fn library_links_start_at_the_root_and_open_from_any_folder() {
    let names = [
        "a.md",
        "筆記/我的 筆記.md",
        "c#/a(1.md",
        "a)b/x.md",
        "100%.md",
        "a%20b.md",
        "a%20b c.md",
        "[甲]_乙_.md",
    ];
    for name in names {
        let path = at(name);
        let decoy = at("a b.md");
        let link = link_of(&path, "# 甲\n");
        let found = opens(&link, &at("別處/深處"), Some(&root()), &[&path, &decoy]);
        assert_eq!(found, path, "{link}");
    }
    assert_eq!(
        link_of(&at("筆記/我的 筆記.md"), "# 甲\n"),
        "[甲](</筆記/我的 筆記.md>)"
    );
}

#[cfg(windows)]
#[test]
fn links_outside_libraries_are_absolute_and_open_from_anywhere() {
    let document = Document::new("# 甲\n");
    for (path, dest) in [
        (r"D:\文件\a.md", "D:/文件/a.md"),
        (r"D:\我的 文件\a.md", "<D:/我的 文件/a.md>"),
        (r"\\server\share\a.md", "//server/share/a.md"),
    ] {
        let path = Path::new(path);
        let link = markdown_link(path, Some(&document), None);
        assert_eq!(link, format!("[甲]({dest})"));
        for library in [Some(root()), None] {
            let found = opens(&link, &at("筆記"), library.as_deref(), &[path]);
            assert_eq!(found, path, "{link}");
        }
    }
}

#[test]
fn titles_keep_their_text_inside_the_link() {
    let titles = [
        "陣列 a[0] 與 ]",
        "*星號* 和 _底線_",
        "snake_case_name",
        "`code` 與 <b>標籤</b>",
        "R&D、A & B、&amp;",
        "反斜線 \\ 結尾\\",
        "~~刪除~~",
    ];
    for title in titles {
        let source = format!("---\ntitle: '{title}'\n---\n");
        let link = link_of(&at("a.md"), &source);
        assert_eq!(shown(&link), title, "{link}");
        assert_eq!(links(&Document::new(link.as_str())).len(), 1, "{link}");
    }
    assert_eq!(
        link_of(&at("a.md"), "# snake_case & 其他\n"),
        "[snake_case & 其他](/a.md)"
    );
}

#[test]
fn markers_in_titles_are_plain_text_inside_the_link() {
    let headings = [
        "密碼 >!pw!<",
        "帳密>!pw!<備份",
        ">!pw!<<b",
        ">!p*w_[x]!<（舊）",
        ">!甲\\!<pw!<乙",
        ">!甲\\!< pw!<",
        "甲 >!pw!< 乙 >!pw!<丙",
        "只有 >! 開頭",
        "只有 !< 結尾",
        "反斜線\\\\>!pw!<",
    ];
    for heading in headings {
        let link = link_of(&at("a.md"), &format!("# {heading}\n"));
        let around = format!(">!前 {link} 後!< 尾");
        let expected = heading.replace("\\!", "!").replace("\\\\", "\\");
        assert_eq!(shown(&link), expected, "{link}");
        assert_eq!(private_spans(&link), [], "{link}");
        let outer = private_spans(&around);
        assert_eq!(outer.len(), 1, "{around}");
        assert_eq!(&around[outer[0].close..], "!< 尾");
        assert_eq!(links(&Document::new(link.as_str())).len(), 1, "{link}");
    }
    assert_eq!(
        link_of(&at("a.md"), "# 帳密>!pw!<備份\n"),
        "[帳密\\>!pw\\!\\<備份](/a.md)"
    );
}
