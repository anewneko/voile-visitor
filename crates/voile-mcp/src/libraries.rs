use std::path::Path;

use voile_core::library::{Library, LibraryEntry, Registry, Scope};

use crate::options::Options;

const NO_LIBRARY: &str =
    "還沒有新增任何書庫。請在 voile-visitor 按「⋯」→「書庫」→「新增書庫…」選資料夾。";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    Read,
    Write,
}

pub(crate) fn load(options: &Options) -> Result<Registry, String> {
    let registry = Registry::load(&options.config)
        .map_err(|error| error.to_string())?
        .visible();
    if registry.entries().is_empty() {
        return Err(NO_LIBRARY.to_owned());
    }
    Ok(registry)
}

pub(crate) fn authorize(
    options: &Options,
    registry: &Registry,
    entry: &LibraryEntry,
    purpose: Purpose,
) -> Result<(), String> {
    if purpose == Purpose::Read {
        return Ok(());
    }
    if options.read_only {
        return Err(
            "這個 MCP server 以 --read-only 啟動，所有書庫都是唯讀，沒有做任何修改。\
要修改時，請使用者拿掉登錄 MCP 時的 --read-only 參數，再重新啟動 server。"
                .to_owned(),
        );
    }
    if !registry.access(entry).allows_writing() {
        return Err(format!(
            "使用者把書庫「{}」設為唯讀，沒有做任何修改。要修改時，請使用者在 voile-visitor 按「⋯」→「書庫」，\
把這個書庫的 AI 權限改成「可編輯」。",
            entry.name()
        ));
    }
    Ok(())
}

pub(crate) fn scope(registry: &Registry, library: Option<&str>) -> Result<Scope, String> {
    match library.map(str::trim).filter(|wanted| !wanted.is_empty()) {
        Some(wanted) => Ok(Scope::One(find(registry, wanted)?.id().clone())),
        None => Ok(Scope::All),
    }
}

pub(crate) fn find<'a>(registry: &'a Registry, wanted: &str) -> Result<&'a LibraryEntry, String> {
    let entries = registry.entries();
    let is_root = |entry: &&LibraryEntry| {
        entry.id().as_str() == wanted
            || entry
                .relative(Path::new(wanted))
                .is_some_and(|relative| relative.is_empty())
    };
    if let Some(entry) = entries.iter().find(is_root) {
        return Ok(entry);
    }
    let lowered = wanted.to_lowercase();
    let named: Vec<&LibraryEntry> = entries
        .iter()
        .filter(|entry| entry.name().to_lowercase() == lowered)
        .collect();
    match named.as_slice() {
        [entry] => Ok(entry),
        [] => Err(format!(
            "找不到書庫「{wanted}」。已新增的書庫：{}",
            describe(entries.iter())
        )),
        _ => Err(format!(
            "有 {} 個書庫叫「{wanted}」，請改用根目錄路徑指定：{}",
            named.len(),
            describe(named.into_iter())
        )),
    }
}

pub(crate) fn open(
    registry: &Registry,
    entry: &LibraryEntry,
    problems: &mut Vec<String>,
) -> Option<Library> {
    let mut library = match Library::open(entry, &registry.index_file(entry)) {
        Ok(library) => library,
        Err(error) => {
            problems.push(format!("書庫「{}」：{error}", entry.name()));
            return None;
        }
    };
    if let Err(error) = library.scan(|_| {}) {
        problems.push(format!(
            "書庫「{}」：{error}（使用上次的索引）",
            entry.name()
        ));
    }
    Some(library)
}

pub(crate) fn refresh(registry: &Registry, scope: &Scope, problems: &mut Vec<String>) {
    for entry in registry.select(scope) {
        open(registry, entry, problems);
    }
}

fn describe<'a>(entries: impl Iterator<Item = &'a LibraryEntry>) -> String {
    entries
        .map(|entry| format!("「{}」（{}）", entry.name(), entry.root().display()))
        .collect::<Vec<_>>()
        .join("、")
}

#[cfg(test)]
mod tests {
    use voile_core::library::{Library, Scope};

    use super::{find, load, open, scope};
    use crate::fixture::Fixture;

    #[test]
    fn an_empty_registry_explains_how_to_add_a_library() {
        let fixture = Fixture::empty("empty-registry");
        let error = load(fixture.options()).unwrap_err();
        assert!(error.contains("新增書庫"));
    }

    #[test]
    fn libraries_are_found_by_name_root_or_id() {
        let fixture = Fixture::new("find");
        let registry = load(fixture.options()).unwrap();
        let entry = &registry.entries()[0];
        let name = entry.name();
        assert_eq!(find(&registry, &name).unwrap(), entry);
        assert_eq!(find(&registry, &name.to_uppercase()).unwrap(), entry);
        let root = entry.root().display().to_string();
        assert_eq!(find(&registry, &root).unwrap(), entry);
        assert_eq!(find(&registry, &format!("{root}\\")).unwrap(), entry);
        assert_eq!(find(&registry, entry.id().as_str()).unwrap(), entry);
    }

    #[test]
    fn an_unknown_library_lists_the_registered_ones() {
        let fixture = Fixture::new("unknown");
        let registry = load(fixture.options()).unwrap();
        let error = find(&registry, "不存在").unwrap_err();
        assert!(error.contains("不存在"));
        assert!(error.contains(&registry.entries()[0].name()));
    }

    #[test]
    fn same_named_libraries_must_be_given_by_root() {
        let mut fixture = Fixture::new("twins");
        let other = fixture.add_library("twins-other", "books");
        let registry = load(fixture.options()).unwrap();
        assert_eq!(registry.entries()[0].name(), "books");
        assert_eq!(other.name(), "books");
        let error = find(&registry, "books").unwrap_err();
        assert!(error.contains("根目錄"));
        let root = other.root().display().to_string();
        assert_eq!(find(&registry, &root).unwrap(), &other);
    }

    #[test]
    fn a_blank_library_means_every_library() {
        let fixture = Fixture::new("blank");
        let registry = load(fixture.options()).unwrap();
        assert_eq!(scope(&registry, None).unwrap(), Scope::All);
        assert_eq!(scope(&registry, Some("  ")).unwrap(), Scope::All);
        let id = registry.entries()[0].id().clone();
        assert_eq!(scope(&registry, Some("books")).unwrap(), Scope::One(id));
    }

    #[test]
    fn works_while_another_program_holds_the_index() {
        let fixture = Fixture::new("shared");
        fixture.write("a.md", "甲\n");
        let registry = load(fixture.options()).unwrap();
        let entry = &registry.entries()[0];
        let mut held = Library::open(entry, &registry.index_file(entry)).unwrap();
        held.scan(|_| {}).unwrap();
        fixture.write("b.md", "乙\n");
        let mut problems = Vec::new();
        let library = open(&registry, entry, &mut problems).unwrap();
        assert_eq!(problems, Vec::<String>::new());
        assert_eq!(library.count().unwrap(), 2);
        assert_eq!(held.count().unwrap(), 2);
        fixture.write("c.md", "丙\n");
        held.scan(|_| {}).unwrap();
        assert_eq!(library.count().unwrap(), 3);
    }
}
