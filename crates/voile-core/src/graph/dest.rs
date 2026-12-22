use std::borrow::Cow;
use std::fmt::Write as _;
use std::path::{Component, Path, PathBuf};

use crate::library::{path_key, relative_to};
use crate::link::{LinkTarget, normalize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Style {
    Relative { dot: bool },
    Rooted,
    Absolute { backslash: bool },
    FileUrl,
}

#[derive(Debug, Clone, Copy)]
struct Encoding {
    escapes: bool,
    non_ascii: bool,
}

pub(crate) struct Written<'a> {
    fragment: Cow<'a, str>,
    style: Style,
    encoding: Encoding,
}

impl<'a> Written<'a> {
    pub(crate) fn parse(raw: &'a str, root: Option<&Path>) -> Self {
        let (path, fragment) = raw.find('#').map_or((raw, ""), |at| raw.split_at(at));
        let style = style_of(path, root);
        let encoding = Encoding {
            escapes: crate::link::percent_decode(path).is_some(),
            non_ascii: has_non_ascii_escape(path),
        };
        Self {
            fragment: Cow::Borrowed(fragment),
            style,
            encoding,
        }
    }

    pub(crate) fn with_anchor(mut self, anchor: Option<&str>) -> Self {
        self.fragment = match anchor {
            None => Cow::Borrowed(""),
            Some(anchor) => Cow::Owned(format!("#{}", encode_anchor(anchor, &self.fragment))),
        };
        self
    }

    pub(crate) fn fragment(&self) -> &str {
        &self.fragment
    }

    pub(crate) fn retarget(
        &self,
        document_dir: &Path,
        root: Option<&Path>,
        target: &Path,
        angled: bool,
    ) -> String {
        let text = match self.style {
            Style::Relative { dot } => relative_text(document_dir, target, dot),
            Style::Rooted => root.and_then(|root| relative_to(root, target)).map_or_else(
                || relative_text(document_dir, target, false),
                |inside| format!("/{inside}"),
            ),
            Style::Absolute { backslash } => absolute_text(target, backslash),
            Style::FileUrl => format!("file:///{}", absolute_text(target, false)),
        };
        let separator_is_backslash = matches!(self.style, Style::Absolute { backslash: true });
        let encoded = encode(&text, self.encoding, separator_is_backslash);
        if angled {
            format!("{encoded}{}", self.fragment)
        } else if encoded.contains(' ') {
            format!("<{encoded}{}>", self.fragment)
        } else {
            format!("{}{}", escape_unbalanced_parens(&encoded), self.fragment)
        }
    }
}

pub(super) fn fresh_dest(target: &Path, root: Option<&Path>) -> String {
    let inside = root.and_then(|root| relative_to(root, target));
    let (style, plain) = match inside {
        Some(inside) => (Style::Rooted, inside),
        None => (
            Style::Absolute { backslash: false },
            absolute_text(target, false),
        ),
    };
    let written = Written {
        fragment: Cow::Borrowed(""),
        style,
        encoding: Encoding {
            escapes: crate::link::percent_decode(&plain).is_some(),
            non_ascii: false,
        },
    };
    written.retarget(Path::new(""), root, target, false)
}

fn style_of(path: &str, root: Option<&Path>) -> Style {
    let lower = path.to_ascii_lowercase();
    if lower.starts_with("file:") {
        return Style::FileUrl;
    }
    let rooted = path.starts_with(['/', '\\']) && !path[1..].starts_with(['/', '\\']);
    if rooted && root.is_some() {
        return Style::Rooted;
    }
    let decoded = crate::link::decode_or_keep(path);
    let has_drive =
        decoded.as_bytes().get(1) == Some(&b':') && decoded.as_bytes()[0].is_ascii_alphabetic();
    if rooted || has_drive || Path::new(&decoded).is_absolute() {
        let backslash = path.contains('\\') && !path.contains('/');
        return Style::Absolute { backslash };
    }
    Style::Relative {
        dot: path.starts_with("./"),
    }
}

fn has_non_ascii_escape(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.windows(3).any(|window| {
        window[0] == b'%'
            && matches!(window[1], b'8'..=b'9' | b'a'..=b'f' | b'A'..=b'F')
            && window[2].is_ascii_hexdigit()
    })
}

fn relative_text(document_dir: &Path, target: &Path, dot: bool) -> String {
    match relative_path(document_dir, target) {
        Some(text) if dot && !text.starts_with("../") => format!("./{text}"),
        Some(text) => text,
        None => absolute_text(target, false),
    }
}

pub(crate) fn relative_path(dir: &Path, target: &Path) -> Option<String> {
    let dir = normalize(dir);
    let target = normalize(target);
    let dir: Vec<Component<'_>> = dir.components().collect();
    let target: Vec<Component<'_>> = target.components().collect();
    let common = dir
        .iter()
        .zip(&target)
        .take_while(|(a, b)| same_component(a, b))
        .count();
    if common == 0 {
        return None;
    }
    let mut parts: Vec<String> = vec![String::from(".."); dir.len() - common];
    parts.extend(
        target[common..]
            .iter()
            .map(|part| part.as_os_str().to_string_lossy().into_owned()),
    );
    Some(parts.join("/"))
}

fn same_component(a: &Component<'_>, b: &Component<'_>) -> bool {
    path_key(Path::new(a.as_os_str())) == path_key(Path::new(b.as_os_str()))
}

fn absolute_text(target: &Path, backslash: bool) -> String {
    let text = target.to_string_lossy();
    if backslash {
        text.replace('/', "\\")
    } else {
        text.replace('\\', "/")
    }
}

fn encode(text: &str, encoding: Encoding, keep_backslash: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            ' ' if encoding.escapes => out.push_str("%20"),
            '%' if encoding.escapes => out.push_str("%25"),
            '#' | '<' | '>' => push_escaped(&mut out, c),
            '\\' if !keep_backslash => push_escaped(&mut out, c),
            c if c.is_control() => push_escaped(&mut out, c),
            c if !c.is_ascii() && encoding.non_ascii => push_escaped(&mut out, c),
            c => out.push(c),
        }
    }
    out
}

fn encode_anchor(anchor: &str, old: &str) -> String {
    let escaped = crate::link::percent_decode(old.trim_start_matches('#')).is_some();
    let mut out = String::with_capacity(anchor.len());
    for c in anchor.chars() {
        match c {
            '%' | ' ' | '<' | '>' | '(' | ')' | '\\' => push_escaped(&mut out, c),
            c if c.is_control() => push_escaped(&mut out, c),
            c if !c.is_ascii() && escaped => push_escaped(&mut out, c),
            c => out.push(c),
        }
    }
    out
}

fn push_escaped(out: &mut String, c: char) {
    let mut buffer = [0u8; 4];
    for byte in c.encode_utf8(&mut buffer).bytes() {
        let _ = write!(out, "%{byte:02X}");
    }
}

fn escape_unbalanced_parens(text: &str) -> String {
    let mut depth = 0i32;
    let mut balanced = true;
    for c in text.chars() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                balanced &= depth >= 0;
            }
            _ => {}
        }
    }
    if balanced && depth == 0 {
        return text.to_owned();
    }
    text.replace('(', "\\(").replace(')', "\\)")
}

pub(crate) fn same_path(a: &Path, b: &Path) -> bool {
    path_key(&normalize(a)) == path_key(&normalize(b))
}

pub(crate) struct Resolved {
    pub(crate) path: PathBuf,
    pub(crate) anchor: Option<String>,
    pub(crate) same_document: bool,
}

pub(crate) fn resolve(dest: &str, document: &Path, root: Option<&Path>) -> Option<Resolved> {
    let dir = document.parent().unwrap_or(Path::new(""));
    match LinkTarget::resolve_in(dest, dir, root) {
        LinkTarget::File { path, anchor } => Some(Resolved {
            path,
            anchor,
            same_document: false,
        }),
        LinkTarget::SameDocument { anchor } => Some(Resolved {
            path: document.to_path_buf(),
            anchor,
            same_document: true,
        }),
        LinkTarget::External(_) | LinkTarget::Unsupported(_) => None,
    }
}
