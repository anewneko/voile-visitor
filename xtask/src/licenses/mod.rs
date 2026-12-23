mod package;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::ffi::OsStr;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::Command;

use package::{Package, shipped_packages};
use serde_json::Value;

const TARGET: &str = "x86_64-pc-windows-msvc";
const FILE_MARKS: [&str; 5] = ["license", "licence", "copying", "copyright", "notice"];
const RULE: &str =
    "================================================================================";
const MIT: &str = include_str!("../../../packaging/licenses/MIT.txt");
const APACHE: &str = include_str!("../../../packaging/licenses/Apache-2.0.txt");
const BOOST: &str = include_str!("../../../packaging/licenses/BSL-1.0.txt");
const PUBLIC_DOMAIN: &str =
    "作者以 CC0 1.0 放棄著作權：\nhttps://creativecommons.org/publicdomain/zero/1.0/legalcode\n";

struct Notice {
    text: String,
    users: Vec<String>,
}

pub(crate) fn third_party_notices(root: &Path, cargo: &OsStr) -> Result<String, String> {
    let packages = shipped_packages(&read_metadata(root, cargo)?);
    if packages.is_empty() {
        return Err("cargo metadata 沒有列出任何第三方套件".to_owned());
    }
    let notices = collect_notices(&packages)?;
    Ok(render(&packages, &notices))
}

fn read_metadata(root: &Path, cargo: &OsStr) -> Result<Value, String> {
    let output = Command::new(cargo)
        .current_dir(root)
        .args(["metadata", "--format-version", "1", "--locked"])
        .args(["--filter-platform", TARGET])
        .output()
        .map_err(|err| format!("無法執行 cargo metadata：{err}"))?;
    if !output.status.success() {
        return Err(format!(
            "cargo metadata 失敗：{}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    serde_json::from_slice(&output.stdout)
        .map_err(|err| format!("無法解讀 cargo metadata 的輸出：{err}"))
}

fn collect_notices(packages: &[Package]) -> Result<Vec<Notice>, String> {
    let mut own = Vec::with_capacity(packages.len());
    let mut by_repository: HashMap<&str, Vec<String>> = HashMap::new();
    for package in packages {
        let texts = license_files(&package.dir)
            .map_err(|err| format!("無法讀取 {} 的授權檔：{err}", package.label()))?;
        if !texts.is_empty() && !package.repository.is_empty() {
            by_repository
                .entry(&package.repository)
                .or_insert_with(|| texts.clone());
        }
        own.push(texts);
    }

    let mut notices: Vec<Notice> = Vec::new();
    for (package, texts) in packages.iter().zip(own) {
        let texts = if texts.is_empty() {
            match by_repository.get(package.repository.as_str()) {
                Some(shared) => shared.clone(),
                None => vec![standard_text(package)?],
            }
        } else {
            texts
        };
        for text in texts {
            match notices.iter_mut().find(|notice| notice.text == text) {
                Some(notice) => notice.users.push(package.label()),
                None => notices.push(Notice {
                    text,
                    users: vec![package.label()],
                }),
            }
        }
    }
    Ok(notices)
}

fn license_files(dir: &Path) -> std::io::Result<Vec<String>> {
    let mut paths = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_file() && is_license_name(&path) {
            paths.push(path);
        }
    }
    paths.sort();
    paths
        .iter()
        .map(|path| {
            let bytes = fs::read(path)?;
            let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
            Ok(format!("{}\n", text.trim_matches(['\n', '\u{feff}'])))
        })
        .collect()
}

fn is_license_name(path: &Path) -> bool {
    let source_code = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("rs"));
    !source_code
        && path
            .file_name()
            .and_then(OsStr::to_str)
            .is_some_and(|name| {
                let name = name.to_ascii_lowercase();
                FILE_MARKS.iter().any(|mark| name.contains(mark))
            })
}

fn standard_text(package: &Package) -> Result<String, String> {
    let holder = if package.authors.is_empty() {
        format!("The {} contributors", package.name)
    } else {
        package.authors.join(", ")
    };
    let license = &package.license;
    let body = if license.contains("MIT") {
        MIT
    } else if license.contains("Apache-2.0") {
        APACHE
    } else if license.contains("BSL-1.0") {
        BOOST
    } else if license.contains("CC0-1.0") {
        PUBLIC_DOMAIN
    } else {
        return Err(format!(
            "{} 沒有附授權檔，也沒有「{license}」的標準條文，請補到 packaging/licenses/",
            package.label()
        ));
    };
    Ok(format!("Copyright (c) {holder}\n\n{body}"))
}

fn render(packages: &[Package], notices: &[Notice]) -> String {
    let mut out = String::from(
        "ヴワルビジター（Voile Visitor）使用的第三方軟體與授權\n\n\
         內建字型的授權在同一個資料夾的 OFL-Noto.txt 與 LICENSE-DejaVu.txt。\n\
         各套件的原始碼可以從下列網址取得。\n\n",
    );
    for package in packages {
        let source = if package.repository.is_empty() {
            format!("https://crates.io/crates/{}", package.name)
        } else {
            package.repository.clone()
        };
        let _ = writeln!(out, "- {}（{}）{source}", package.label(), package.license);
    }
    out.push_str("- Rust 標準函式庫（MIT OR Apache-2.0）https://github.com/rust-lang/rust\n");
    out.push_str("- SQLite（公有領域）https://sqlite.org/copyright.html\n");

    for notice in notices {
        push_section(&mut out, &notice.users.join("、"), &notice.text);
    }
    push_section(
        &mut out,
        "Rust 標準函式庫",
        &format!("Copyright (c) The Rust Project Contributors\n\n{MIT}"),
    );
    for license in two_face::acknowledgement::listing().for_syntaxes() {
        push_section(
            &mut out,
            &format!("程式碼高亮的語法定義：{}", license.rel_path.display()),
            &license.text,
        );
    }
    out
}

fn push_section(out: &mut String, users: &str, text: &str) {
    let _ = write!(out, "\n{RULE}\n{users}\n{RULE}\n\n{}\n", text.trim_end());
}
