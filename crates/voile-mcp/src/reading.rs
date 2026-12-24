use std::path::{Path, PathBuf};

use schemars::JsonSchema;
use serde::Deserialize;
use voile_core::amend::{self, AmendError, Stamp};
use voile_core::library::{IndexedDocument, Library, LibraryEntry, Registry};
use voile_core::privacy;

use crate::books::Book;
use crate::libraries::{self, Purpose};
use crate::options::Options;

#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
pub(crate) struct ReadParams {
    #[schemars(
        description = "文件路徑：絕對路徑（seek、catalog 回傳的 path），或相對於書庫根目錄的路徑（relative）"
    )]
    pub(crate) path: String,
    #[schemars(
        description = "path 是相對路徑時，所在書庫的名稱或根目錄；只有一個書庫有這個路徑時可省略"
    )]
    #[serde(default)]
    pub(crate) library: Option<String>,
}

#[derive(Debug)]
pub(crate) struct BookText {
    pub(crate) book: Book,
    pub(crate) content: String,
    pub(crate) stamp: Stamp,
}

pub(crate) struct OpenBook {
    pub(crate) registry: Registry,
    pub(crate) entry: LibraryEntry,
    pub(crate) library: Library,
    pub(crate) path: PathBuf,
    pub(crate) document: IndexedDocument,
}

impl OpenBook {
    pub(crate) fn reload(&mut self) -> Result<(), String> {
        self.document = indexed(&mut self.library, &self.path)?;
        Ok(())
    }
}

pub(crate) fn indexed(library: &mut Library, path: &Path) -> Result<IndexedDocument, String> {
    library
        .apply(&[path.to_path_buf()])
        .map_err(|error| format!("更新索引失敗：{error}"))?;
    library
        .document(path)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "索引中找不到它".to_owned())
}

pub(crate) fn read_book(options: &Options, params: &ReadParams) -> Result<BookText, String> {
    let open = open_book(
        options,
        Purpose::Read,
        &params.path,
        params.library.as_deref(),
    )?;
    let read = amend::read(&open.path).map_err(|error| match error {
        AmendError::NotUtf8 { path } => format!("{} 不是 UTF-8 文字，無法讀取", path.display()),
        other => other.to_string(),
    })?;
    Ok(BookText {
        book: Book::new(&open.entry, open.document),
        content: privacy::redact(&read.text).into_owned(),
        stamp: read.stamp,
    })
}

pub(crate) fn open_book(
    options: &Options,
    purpose: Purpose,
    wanted: &str,
    library: Option<&str>,
) -> Result<OpenBook, String> {
    let registry = libraries::load(options)?;
    let wanted = wanted.trim();
    if wanted.is_empty() {
        return Err("請給文件路徑（path）".to_owned());
    }
    let (entry, path) = locate(&registry, wanted, library)?;
    let entry = entry.clone();
    libraries::authorize(options, &registry, &entry, purpose)?;
    refuse_links(&entry, &path)?;
    let mut problems = Vec::new();
    let Some(mut library) = libraries::open(&registry, &entry, &mut problems) else {
        return Err(problems.join("\n"));
    };
    library
        .apply(std::slice::from_ref(&path))
        .map_err(|error| error.to_string())?;
    let document = library
        .document(&path)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| not_a_book(&path))?;
    Ok(OpenBook {
        registry,
        entry,
        library,
        path,
        document,
    })
}

fn locate<'a>(
    registry: &'a Registry,
    wanted: &str,
    library: Option<&str>,
) -> Result<(&'a LibraryEntry, PathBuf), String> {
    let given = Path::new(wanted);
    if given.is_absolute() {
        let entry = registry.library_of(given).ok_or_else(|| {
            format!(
                "{} 不在任何書庫內。這個 server 只處理書庫中的文件",
                given.display()
            )
        })?;
        return Ok((entry, given.to_path_buf()));
    }
    if let Some(name) = library.map(str::trim).filter(|name| !name.is_empty()) {
        let entry = libraries::find(registry, name)?;
        return inside(entry, wanted)
            .map(|path| (entry, path))
            .ok_or_else(|| format!("{wanted} 不在書庫「{}」內", entry.name()));
    }
    let found: Vec<(&LibraryEntry, PathBuf)> = registry
        .entries()
        .iter()
        .filter_map(|entry| inside(entry, wanted).map(|path| (entry, path)))
        .filter(|(_, path)| path.is_file())
        .collect();
    match <[_; 1]>::try_from(found) {
        Ok([found]) => Ok(found),
        Err(found) if found.is_empty() => Err(format!("沒有任何書庫有 {wanted} 這份文件")),
        Err(found) => Err(format!(
            "{} 個書庫都有 {wanted}，請用 library 指定書庫：{}",
            found.len(),
            found
                .iter()
                .map(|(entry, _)| format!("「{}」（{}）", entry.name(), entry.root().display()))
                .collect::<Vec<_>>()
                .join("、")
        )),
    }
}

fn inside(entry: &LibraryEntry, relative: &str) -> Option<PathBuf> {
    let path = entry.root().join(relative);
    entry
        .relative(&path)
        .filter(|relative| !relative.is_empty())
        .map(|_| path)
}

pub(crate) fn refuse_links(entry: &LibraryEntry, path: &Path) -> Result<(), String> {
    if entry.crosses_link(path) {
        return Err(format!(
            "{} 經過捷徑（符號連結），書庫不收錄捷徑裡的檔案",
            path.display()
        ));
    }
    Ok(())
}

fn not_a_book(path: &Path) -> String {
    let reason = if path.is_file() {
        "不是書庫收錄的文件（只收 .md、.markdown，不收以 . 開頭的檔案與資料夾、node_modules 內的檔案）"
    } else {
        "找不到這份文件"
    };
    format!("{}：{reason}", path.display())
}

#[cfg(test)]
mod tests {
    use super::{ReadParams, read_book};
    use crate::fixture::{Fixture, write_under};

    fn params(path: &str) -> ReadParams {
        ReadParams {
            path: path.to_owned(),
            library: None,
        }
    }

    #[test]
    fn reads_the_whole_text_byte_for_byte() {
        let fixture = Fixture::new("read");
        let text = "---\r\ntitle: 標題\r\ntags: [a, b]\r\n---\r\n內容\r\n沒有結尾換行";
        let path = fixture.write("子/書.md", text);
        let read = read_book(fixture.options(), &params(&path.display().to_string())).unwrap();
        assert_eq!(read.content, text);
        assert_eq!(read.book.path, path);
        assert_eq!(read.book.relative, "子/書.md");
        assert_eq!(read.book.title, "標題");
        assert_eq!(read.book.tags, ["a", "b"]);
    }

    #[test]
    fn accepts_a_path_relative_to_the_library() {
        let mut fixture = Fixture::new("read-relative");
        let path = fixture.write("子/書.md", "甲\n");
        assert_eq!(
            read_book(fixture.options(), &params("子/書.md"))
                .unwrap()
                .book
                .path,
            path
        );
        assert_eq!(
            read_book(fixture.options(), &params("子\\書.md"))
                .unwrap()
                .content,
            "甲\n"
        );
        let other = fixture.add_library("read-relative-other", "other");
        write_under(other.root(), "子/書.md", "乙\n");
        let ambiguous = read_book(fixture.options(), &params("子/書.md")).unwrap_err();
        assert!(ambiguous.contains("library"));
        let chosen = ReadParams {
            library: Some("other".to_owned()),
            ..params("子/書.md")
        };
        assert_eq!(
            read_book(fixture.options(), &chosen).unwrap().content,
            "乙\n"
        );
    }

    #[test]
    fn reads_a_file_written_after_the_last_scan() {
        let fixture = Fixture::new("read-new");
        fixture.write("舊.md", "舊\n");
        read_book(fixture.options(), &params("舊.md")).unwrap();
        let path = fixture.write("新.md", "# 新的標題\n");
        let read = read_book(fixture.options(), &params(&path.display().to_string())).unwrap();
        assert_eq!(read.book.title, "新的標題");
    }

    #[test]
    fn refuses_files_outside_the_libraries() {
        let fixture = Fixture::new("read-outside");
        let outside = write_under(fixture.config(), "x.md", "外面\n");
        let error = read_book(fixture.options(), &params(&outside.display().to_string()));
        assert!(error.unwrap_err().contains("不在任何書庫內"));
        let escape = read_book(fixture.options(), &params("../config/x.md"));
        assert!(escape.is_err());
    }

    #[test]
    fn refuses_files_the_library_does_not_hold() {
        let fixture = Fixture::new("read-skipped");
        let text = fixture.write("筆記.txt", "文字\n");
        let hidden = fixture.write(".隱藏.md", "隱藏\n");
        for path in [text, hidden] {
            let error = read_book(fixture.options(), &params(&path.display().to_string()));
            assert!(error.unwrap_err().contains("不是書庫收錄的文件"));
        }
        let missing = fixture.books().join("沒有.md");
        let error = read_book(fixture.options(), &params(&missing.display().to_string()));
        assert!(error.unwrap_err().contains("找不到"));
    }

    #[test]
    fn reports_text_that_is_not_utf8() {
        let fixture = Fixture::new("read-binary");
        let path = fixture.books().join("壞.md");
        std::fs::write(&path, [0xff, 0xfe, 0x00, 0x41]).unwrap();
        let error = read_book(fixture.options(), &params(&path.display().to_string()));
        assert!(error.unwrap_err().contains("UTF-8"));
    }

    #[test]
    fn private_content_is_redacted_and_the_rest_is_untouched() {
        let fixture = Fixture::new("read-private");
        let text = "# 主機 >!內網!<

帳號：admin
密碼：>!hunter2!<
`>!程式碼!<`

---
密碼：>!hunter3!<

---
底線式標題 >!hunter4!<
---";
        let path = fixture.write("帳密.md", text);
        let read = read_book(fixture.options(), &params(&path.display().to_string())).unwrap();
        assert_eq!(
            read.content,
            "# 主機 >!內網!<

帳號：admin
密碼：>!（已遮蔽）!<
`>!（已遮蔽）!<`

---
密碼：>!（已遮蔽）!<

---
底線式標題 >!hunter4!<
---"
        );
        assert_eq!(read.book.title, "主機 >!內網!<");
    }
}
