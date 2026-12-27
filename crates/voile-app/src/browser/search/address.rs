use std::path::Path;

use voile_core::disk::PathKind;
use voile_core::link::{LinkTarget, is_markdown_path};

const SEARCH_PREFIXES: [char; 2] = ['?', '？'];

pub(crate) fn search_text(input: &str, target: &LinkTarget, kind: PathKind) -> Option<String> {
    if let Some(rest) = input.strip_prefix(SEARCH_PREFIXES) {
        return Some(rest.trim().to_owned());
    }
    if !matches!(target, LinkTarget::File { .. }) {
        return None;
    }
    (kind == PathKind::Missing && !looks_like_path(input)).then(|| input.to_owned())
}

fn looks_like_path(input: &str) -> bool {
    input.contains(['\\', '/'])
        || input.starts_with(['.', '~'])
        || has_drive(input)
        || is_markdown_path(Path::new(input))
}

fn has_drive(input: &str) -> bool {
    let mut chars = input.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic()) && chars.next() == Some(':')
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use voile_core::disk::{PathKind, path_kind};
    use voile_core::link::LinkTarget;

    use super::search_text;

    fn classify(input: &str) -> Option<String> {
        let base = std::env::temp_dir();
        search_text(input, &LinkTarget::resolve(input, &base), PathKind::Missing)
    }

    #[test]
    fn plain_words_are_searched() {
        assert_eq!(classify("索引"), Some("索引".to_owned()));
        assert_eq!(classify("書庫 索引"), Some("書庫 索引".to_owned()));
        assert_eq!(classify("C#"), Some("C#".to_owned()));
        assert_eq!(classify("README"), Some("README".to_owned()));
    }

    #[test]
    fn a_question_mark_always_searches() {
        assert_eq!(classify("? a/b.md"), Some("a/b.md".to_owned()));
        assert_eq!(classify("？筆記"), Some("筆記".to_owned()));
        assert_eq!(classify("?"), Some(String::new()));
    }

    #[test]
    fn things_that_look_like_paths_or_links_are_not_searched() {
        for input in [
            r"筆記\a",
            "docs/a",
            "./a",
            "../a",
            "~/a",
            ".hidden",
            "C:",
            r"D:\不存在",
            "不存在.md",
            "說明.Markdown",
            "https://example.com",
            "mailto:a@b.c",
            "note:x",
            "#標題",
        ] {
            assert_eq!(classify(input), None, "{input}");
        }
    }

    #[test]
    fn existing_files_are_opened_not_searched() {
        let base = std::env::temp_dir();
        let name = format!("voile-search-address-{}", std::process::id());
        let file = base.join(&name);
        std::fs::write(&file, "x").unwrap();
        let target = LinkTarget::resolve(&name, &base);
        assert_eq!(
            search_text(&name, &target, path_kind(Path::new(&file))),
            None
        );
        std::fs::remove_file(&file).unwrap();
        assert!(!Path::new(&file).exists());
        let target = LinkTarget::resolve(&name, &base);
        assert_eq!(
            search_text(&name, &target, path_kind(Path::new(&file))),
            Some(name)
        );
    }
}
