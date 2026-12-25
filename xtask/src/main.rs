#![expect(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "命令列工具以標準輸出回報檢查結果"
)]

mod dist;
mod licenses;
mod wording;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const MAX_LINES: usize = 400;
const SOURCE_DIRS: [&str; 2] = ["crates", "xtask"];
const SKIPPED_DIRS: [&str; 2] = ["target", "fixtures"];

fn main() -> ExitCode {
    match std::env::args().nth(1).as_deref() {
        Some("style") => run_style(),
        Some("dist") => dist::run(&workspace_root()),
        _ => {
            eprintln!("用法：cargo xtask style | cargo xtask dist");
            ExitCode::FAILURE
        }
    }
}

fn run_style() -> ExitCode {
    let root = workspace_root();
    let mut files = Vec::new();
    for dir in SOURCE_DIRS {
        if let Err(err) = collect_rust_files(&root.join(dir), &mut files) {
            eprintln!("無法讀取 {dir}：{err}");
            return ExitCode::FAILURE;
        }
    }
    files.sort();

    let mut violations = Vec::new();
    let mut sources = Vec::new();
    for file in &files {
        let shown = file.strip_prefix(&root).unwrap_or(file);
        match fs::read_to_string(file) {
            Ok(text) => {
                violations.extend(check_source(shown, &text));
                sources.push(wording::Source {
                    path: shown.to_string_lossy().replace('\\', "/"),
                    text,
                });
            }
            Err(err) => violations.push(format!("{}：無法讀取（{err}）", shown.display())),
        }
    }

    violations.extend(wording::check(&sources));

    if violations.is_empty() {
        println!("風格檢查通過（{} 個檔案）", files.len());
        return ExitCode::SUCCESS;
    }
    for violation in &violations {
        eprintln!("{violation}");
    }
    eprintln!("風格檢查失敗：{} 項", violations.len());
    ExitCode::FAILURE
}

fn workspace_root() -> PathBuf {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest_dir.parent().unwrap_or(manifest_dir).to_path_buf()
}

fn collect_rust_files(dir: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            let skipped = path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| SKIPPED_DIRS.contains(&name));
            if !skipped {
                collect_rust_files(&path, files)?;
            }
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            files.push(path);
        }
    }
    Ok(())
}

fn check_source(path: &Path, source: &str) -> Vec<String> {
    let mut violations = Vec::new();
    let line_count = source.lines().count();
    if line_count > MAX_LINES {
        violations.push(format!(
            "{}：{line_count} 行，超過上限 {MAX_LINES} 行",
            path.display()
        ));
    }
    for line in plain_comment_lines(source) {
        violations.push(format!(
            "{}:{line}：不可使用一般註解，只允許 ///、//! 與 // SAFETY:",
            path.display()
        ));
    }
    violations
}

fn plain_comment_lines(source: &str) -> Vec<usize> {
    let mut scanner = Scanner {
        chars: source.chars().collect(),
        pos: 0,
        line: 1,
        found: Vec::new(),
    };
    scanner.run();
    scanner.found.dedup();
    scanner.found
}

struct Scanner {
    chars: Vec<char>,
    pos: usize,
    line: usize,
    found: Vec<usize>,
}

impl Scanner {
    fn peek(&self, offset: usize) -> Option<char> {
        self.chars.get(self.pos + offset).copied()
    }

    fn advance(&mut self) {
        if self.peek(0) == Some('\n') {
            self.line += 1;
        }
        self.pos += 1;
    }

    fn run(&mut self) {
        while let Some(c) = self.peek(0) {
            match c {
                '/' if self.peek(1) == Some('/') => self.line_comment(),
                '/' if self.peek(1) == Some('*') => self.block_comment(),
                '"' => self.quoted_string(),
                '\'' => self.char_or_lifetime(),
                c if c.is_alphabetic() || c == '_' => self.identifier(),
                _ => self.advance(),
            }
        }
    }

    fn line_comment(&mut self) {
        let start = self.pos;
        while self.peek(0).is_some_and(|c| c != '\n') {
            self.pos += 1;
        }
        let text: String = self.chars[start..self.pos].iter().collect();
        let is_doc =
            (text.starts_with("///") && !text.starts_with("////")) || text.starts_with("//!");
        if !is_doc && !text.starts_with("// SAFETY:") {
            self.found.push(self.line);
        }
    }

    fn block_comment(&mut self) {
        let is_doc = match (self.peek(2), self.peek(3)) {
            (Some('!'), _) => true,
            (Some('*'), next) => !matches!(next, Some('*' | '/')),
            _ => false,
        };
        if !is_doc {
            self.found.push(self.line);
        }
        self.pos += 2;
        let mut depth = 1;
        while depth > 0 && self.peek(0).is_some() {
            match (self.peek(0), self.peek(1)) {
                (Some('/'), Some('*')) => {
                    depth += 1;
                    self.pos += 2;
                }
                (Some('*'), Some('/')) => {
                    depth -= 1;
                    self.pos += 2;
                }
                _ => self.advance(),
            }
        }
    }

    fn quoted_string(&mut self) {
        self.pos += 1;
        while let Some(c) = self.peek(0) {
            match c {
                '\\' => {
                    self.pos += 1;
                    self.advance();
                }
                '"' => {
                    self.pos += 1;
                    return;
                }
                _ => self.advance(),
            }
        }
    }

    fn raw_string(&mut self) {
        let mut hashes = 0;
        while self.peek(0) == Some('#') {
            hashes += 1;
            self.pos += 1;
        }
        if self.peek(0) != Some('"') {
            return;
        }
        self.pos += 1;
        while self.peek(0).is_some() {
            let closes =
                self.peek(0) == Some('"') && (1..=hashes).all(|k| self.peek(k) == Some('#'));
            if closes {
                self.pos += 1 + hashes;
                return;
            }
            self.advance();
        }
    }

    fn char_or_lifetime(&mut self) {
        if self.peek(1) == Some('\\') {
            self.pos += 3;
            while self.peek(0).is_some_and(|c| c != '\'' && c != '\n') {
                self.pos += 1;
            }
            self.pos += 1;
        } else if self.peek(2) == Some('\'') {
            self.pos += 3;
        } else {
            self.pos += 1;
        }
    }

    fn identifier(&mut self) {
        let start = self.pos;
        while self
            .peek(0)
            .is_some_and(|c| c.is_alphanumeric() || c == '_')
        {
            self.pos += 1;
        }
        let ident: String = self.chars[start..self.pos].iter().collect();
        if matches!(ident.as_str(), "r" | "br" | "cr") && matches!(self.peek(0), Some('"' | '#')) {
            self.raw_string();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::plain_comment_lines;

    #[test]
    fn allows_doc_comments() {
        let source = "/// a\n//! b\n/** c */\n/*! d */\n";
        assert_eq!(plain_comment_lines(source), Vec::<usize>::new());
    }

    #[test]
    fn allows_safety_comments() {
        let source = "// SAFETY: ok\nunsafe {}\n";
        assert_eq!(plain_comment_lines(source), Vec::<usize>::new());
    }

    #[test]
    fn reports_plain_comments() {
        let source = "let a = 1; // x\n// y\n/* z */\n//// w\n/**/\n";
        assert_eq!(plain_comment_lines(source), vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn ignores_comment_markers_in_literals() {
        let source = concat!(
            "let url = \"http://a\";\n",
            "let raw = r#\"// \"x\" /* y */\"#;\n",
            "let c = '/';\n",
            "let quote = '\\'';\n",
            "fn f<'a>(s: &'a str) {}\n",
        );
        assert_eq!(plain_comment_lines(source), Vec::<usize>::new());
    }

    #[test]
    fn tracks_lines_through_multiline_literals() {
        let source = "let s = \"a\nb\";\nlet r = r\"c\nd\";\n// x\n";
        assert_eq!(plain_comment_lines(source), vec![5]);
    }
}
