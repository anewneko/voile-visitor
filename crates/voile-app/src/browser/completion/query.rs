use std::path::{MAIN_SEPARATOR, is_separator};

const PARENT: &str = "..";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Query {
    pub(crate) head: String,
    pub(crate) stem: String,
    pub(crate) place: Place,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Place {
    Folder { separator: char },
    Sections { document: String },
}

impl Query {
    pub(crate) fn parse(address: &str) -> Self {
        let text = unquoted(address);
        if let Some((document, fragment)) = text.split_once('#') {
            return Self {
                head: format!("{document}#"),
                stem: fragment.to_owned(),
                place: Place::Sections {
                    document: document.to_owned(),
                },
            };
        }
        let (mut head, mut stem) = split_folder(text);
        let separator = head
            .chars()
            .last()
            .filter(|&c| is_separator(c))
            .unwrap_or(MAIN_SEPARATOR);
        if stem == PARENT {
            head.push_str(PARENT);
            head.push(separator);
            stem.clear();
        }
        Self {
            head,
            stem,
            place: Place::Folder { separator },
        }
    }

    pub(crate) fn inside(folder: &str) -> Self {
        let path = folder.split_once('#').map_or(folder, |(path, _)| path);
        let mut query = Self::parse(path);
        if let Place::Folder { separator } = query.place
            && !query.stem.is_empty()
        {
            query.head.push_str(&query.stem);
            query.head.push(separator);
            query.stem.clear();
        }
        query
    }
}

fn unquoted(address: &str) -> &str {
    let trimmed = address.trim();
    if trimmed.starts_with('"') || trimmed.ends_with('"') {
        trimmed.trim_matches('"').trim_start()
    } else {
        address.trim_start()
    }
}

fn split_folder(text: &str) -> (String, String) {
    if let Some(at) = text.rfind(is_separator) {
        let (head, stem) = text.split_at(at + 1);
        return (head.to_owned(), stem.to_owned());
    }
    if let Some((drive, stem)) = text.split_once(':')
        && drive.len() == 1
        && drive.starts_with(|c: char| c.is_ascii_alphabetic())
    {
        return (format!("{drive}:{MAIN_SEPARATOR}"), stem.to_owned());
    }
    (String::new(), text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::{Place, Query};

    fn folder(address: &str) -> (String, String, char) {
        let query = Query::parse(address);
        match query.place {
            Place::Folder { separator } => (query.head, query.stem, separator),
            Place::Sections { .. } => panic!("應該是資料夾：{address}"),
        }
    }

    fn split(head: &str, stem: &str, separator: char) -> (String, String, char) {
        (head.to_owned(), stem.to_owned(), separator)
    }

    #[test]
    fn only_the_last_segment_is_completed_and_its_separator_is_kept() {
        assert_eq!(folder(""), split("", "", '\\'));
        assert_eq!(folder("筆"), split("", "筆", '\\'));
        assert_eq!(folder(r"C:\a\b"), split(r"C:\a\", "b", '\\'));
        assert_eq!(folder("docs/a"), split("docs/", "a", '/'));
        assert_eq!(folder(r"C:\a/b"), split(r"C:\a/", "b", '/'));
        assert_eq!(folder(r"..\..\x y"), split(r"..\..\", "x y", '\\'));
    }

    #[test]
    fn bare_drives_and_parents_become_folders() {
        assert_eq!(folder("C:"), split(r"C:\", "", '\\'));
        assert_eq!(folder("d:me"), split(r"d:\", "me", '\\'));
        assert_eq!(folder(".."), split(r"..\", "", '\\'));
        assert_eq!(folder("../.."), split("../../", "", '/'));
        assert_eq!(folder("."), split("", ".", '\\'));
    }

    #[test]
    fn a_folder_is_entered_with_the_separator_that_was_typed() {
        for (address, head) in [
            ("docs", r"docs\"),
            (r"docs\", r"docs\"),
            ("a/docs", "a/docs/"),
            (r"C:\my docs", r"C:\my docs\"),
            ("C:", r"C:\"),
            ("..", r"..\"),
            (".", r".\"),
            ("docs#安裝", r"docs\"),
        ] {
            let query = Query::inside(address);
            assert_eq!((query.head.as_str(), query.stem.as_str()), (head, ""));
        }
    }

    #[test]
    fn surrounding_quotes_and_leading_blanks_are_dropped() {
        assert_eq!(
            folder(r#""C:\my docs\a""#),
            split(r"C:\my docs\", "a", '\\')
        );
        assert_eq!(folder("  my notes "), split("", "my notes ", '\\'));
    }

    #[test]
    fn text_after_a_hash_is_a_section() {
        let query = Query::parse(r"docs\a.md#安裝");
        assert_eq!(query.head, r"docs\a.md#");
        assert_eq!(query.stem, "安裝");
        assert_eq!(
            query.place,
            Place::Sections {
                document: r"docs\a.md".to_owned()
            }
        );
        assert_eq!(Query::parse("#").head, "#");
    }
}
