use std::collections::BTreeSet;

use voile_core::document::{BlockKind, Document};
use voile_core::library::Metadata;
use voile_core::privacy::redact;

use super::page;
use crate::render::model::{Mark, Node, Privacy, Run};

const PIECES: [&str; 37] = [
    ">!",
    ">!",
    ">!",
    ">!",
    "!<",
    "!<",
    "!<",
    "!<",
    "`",
    "`",
    "``",
    "\\",
    "|",
    " | ",
    "\n",
    "\n",
    "\n\n",
    "\n> ",
    "\n- ",
    "\n\n---\n",
    "\n```\n",
    "\n# ",
    "\n- # ",
    "\n===\n",
    "\n---\n",
    "\n    ",
    "\r\n",
    "**",
    "*",
    "~~",
    "[",
    "](b.md)",
    "](b.md \"",
    "\")",
    "<b>",
    "&#x91;",
    "\u{92}",
];
const DOCUMENTS: u64 = 5_000;

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from((self.0 >> 33) % sides as u64).unwrap()
    }
}

pub(super) fn random_document(seed: u64) -> String {
    let mut dice = Dice(seed);
    let mut text = String::new();
    if dice.roll(4) == 0 {
        text.push_str("| a | b | c |\n|---|---|---|\n");
    }
    for word in 0..3 + dice.roll(14) {
        for _ in 0..dice.roll(3) {
            text.push_str(PIECES[dice.roll(PIECES.len())]);
        }
        text.extend(["w", &word.to_string(), "x"]);
    }
    text.push_str(PIECES[dice.roll(PIECES.len())]);
    text
}

pub(super) fn words(text: &str) -> BTreeSet<String> {
    text.split('w')
        .filter_map(|part| part.split_once('x'))
        .filter(|(digits, _)| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
        .map(|(digits, _)| format!("w{digits}x"))
        .collect()
}

pub(super) fn exposed_words_outside_code(nodes: &[Node]) -> BTreeSet<String> {
    let mut words = BTreeSet::new();
    words_with(
        |run| run.privacy == Privacy::Exposed && !matches!(run.mark, Mark::Code { .. }),
        nodes,
        &mut words,
    );
    words
}

fn words_with(wanted: fn(&Run) -> bool, nodes: &[Node], out: &mut BTreeSet<String>) {
    let mut collect = |runs: &[Run]| {
        for run in runs.iter().filter(|run| wanted(run)) {
            out.extend(words(&run.text));
        }
    };
    for node in nodes {
        match node {
            Node::Heading { text, .. } | Node::Paragraph(text) => collect(text),
            Node::Table(table) => {
                for cell in table.header.iter().chain(table.rows.iter().flatten()) {
                    collect(cell);
                }
            }
            _ => {}
        }
    }
    for node in nodes {
        match node {
            Node::Quote(body) | Node::Footnote { body, .. } => words_with(wanted, body, out),
            Node::List { items, .. } => {
                for item in items {
                    words_with(wanted, &item.body, out);
                }
            }
            _ => {}
        }
    }
}

#[test]
fn everything_shown_as_private_is_redacted_for_ai() {
    let mut seen = 0;
    let mut headings = 0;
    for seed in 0..DOCUMENTS {
        let text = random_document(seed);
        let page = page(&text);
        let redacted = words(&redact(&text));
        let title = Metadata::parse(&text).title.unwrap_or_default();
        let title_words = words(&title);
        let document = Document::new(text.as_str());
        for (block, source) in document.blocks().iter().enumerate() {
            let mut private = BTreeSet::new();
            words_with(
                |run| run.privacy == Privacy::Private,
                page.nodes(block),
                &mut private,
            );
            seen += private.len();
            if matches!(source.kind(), BlockKind::Heading { .. }) {
                headings += 1;
                assert!(private.is_empty(), "標題裡有防窺：{text:?}");
            }
            for word in private {
                assert!(!redacted.contains(&word), "{word} 外洩：{text:?}");
                assert!(!title_words.contains(&word), "標題外洩 {word}：{text:?}");
            }
        }
    }
    assert!(seen > 1000, "隨機文件裡的防窺太少：{seen}");
    assert!(headings > 1000, "隨機文件裡的標題太少：{headings}");
}
