use std::ops::Range;
use std::thread;

use crate::document::SourceRange;
use crate::privacy::{CLOSE, Masked, OPEN, keeps_private, redact};

const WORKERS: u64 = 6;
const VISIBLE: [&str; 50] = [
    "\u{91}",
    "\u{92}",
    "\u{81}",
    "（已遮蔽）",
    "`",
    "``",
    "\\",
    "|",
    " | ",
    "\n",
    "\n",
    "\n",
    "\n\n",
    "\n\n",
    "\n> ",
    "\n- ",
    "\n- [ ] ",
    "\n\n---\n",
    "\n```\n",
    "\n~~~\n",
    "\n# ",
    "\n===\n",
    "\n---\n",
    "\n    ",
    "\r\n",
    "\r",
    "**",
    "*",
    "~~",
    "[",
    "]",
    "[a]",
    "][",
    "](b.md)",
    "](",
    ")",
    "(",
    "![",
    "<",
    ">",
    "<b>",
    "<x a=",
    "<!--",
    "-->",
    "\n[a]: b\n",
    "\n\n[a]: b\n\n",
    "[^a]",
    "\n\n[^a]: ",
    "\"",
    "|---|---|\n",
];
const CONTENTS: [&str; 32] = [
    "（已遮蔽）",
    "\u{92}",
    "p",
    "q w",
    "`",
    "a`b",
    "``",
    "`c`",
    "\\",
    "a\\",
    "|",
    "\\|",
    "[",
    "]",
    "[a]",
    "][",
    "][a",
    "](",
    "[c](d",
    ")",
    "[)",
    "<",
    ">",
    "<x ",
    "-->",
    "<!--",
    "\"",
    "'",
    "*",
    "![",
    "[^a",
    "&amp;",
];
const MARKERS: [&str; 6] = [">!", "!<", ">! ", "\n>!", ">!z!<", "[>!p!<]: b"];

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from((self.0 >> 33) % sides as u64).unwrap()
    }

    fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
        from[self.roll(from.len())]
    }

    fn visible(&mut self, most: usize) -> String {
        let mut text = String::new();
        for _ in 0..self.roll(most) {
            if self.roll(3) == 0 {
                text.push_str(["w", "字", " "][self.roll(3)]);
            } else {
                text.push_str(self.pick(&VISIBLE));
            }
        }
        text
    }

    fn content(&mut self) -> String {
        (0..=self.roll(2)).map(|_| self.pick(&CONTENTS)).collect()
    }

    fn document(&mut self) -> String {
        let mut text = String::new();
        if self.roll(4) == 0 {
            text.push_str("| a | b |\n|---|---|\n| ");
        }
        if self.roll(6) == 0 {
            text.push_str("---\nt: a\n---\n");
        }
        for _ in 0..=self.roll(3) {
            text.push_str(&self.visible(5));
            text.push_str(&[OPEN, &self.content(), CLOSE].concat());
        }
        text.push_str(&self.visible(6));
        text
    }

    fn edit(&mut self, text: &str) -> (SourceRange, String) {
        let bounds: Vec<usize> = (0..=text.len())
            .filter(|at| text.is_char_boundary(*at))
            .collect();
        let start = self.roll(bounds.len());
        let end = (start + self.roll(4)).min(bounds.len() - 1);
        let mut new = self.visible(4);
        if self.roll(8) == 0 {
            new.push_str(self.pick(&MARKERS));
        }
        (SourceRange::new(bounds[start], bounds[end]), new)
    }
}

fn other_world(source: &str, masked: &Masked<'_>, dice: &mut Dice) -> Option<String> {
    let mut text = String::new();
    let mut at = 0;
    for hidden in &masked.hidden {
        text.push_str(&source[at..hidden.source.start]);
        text.push_str(&dice.content());
        at = hidden.source.end;
    }
    text.push_str(&source[at..]);
    (redact(&text) == masked.text()).then_some(text)
}

fn explore(seeds: Range<u64>) {
    let least = usize::try_from((seeds.end - seeds.start) / 20).unwrap();
    let (mut worlds, mut accepted, mut refused) = (0, 0, 0);
    for seed in seeds {
        let mut dice = Dice(seed);
        let source = dice.document();
        let masked = Masked::new(&source);
        assert_eq!(masked.text(), redact(&source));
        let spans_lines = masked.contents().any(|content| content.contains('\r'));
        if masked.hidden.is_empty() || spans_lines {
            continue;
        }
        let edits: Vec<(SourceRange, String)> = (0..4).map(|_| dice.edit(masked.text())).collect();
        let outcomes: Vec<_> = edits
            .iter()
            .map(|(range, new)| masked.replace(*range, new))
            .collect();
        for ((range, new), outcome) in edits.iter().zip(&outcomes) {
            let Ok(changed) = outcome else {
                refused += 1;
                continue;
            };
            accepted += 1;
            assert!(keeps_private(&source, changed), "{source:?} → {changed:?}");
            let mut expected = masked.text().to_owned();
            expected.replace_range(range.to_range(), new);
            assert_eq!(redact(changed), expected, "{source:?}");
        }
        for _ in 0..3 {
            let Some(other) = other_world(&source, &masked, &mut dice) else {
                continue;
            };
            worlds += 1;
            let other_masked = Masked::new(&other);
            for ((range, new), outcome) in edits.iter().zip(&outcomes) {
                assert_eq!(
                    other_masked.replace(*range, new).is_ok(),
                    outcome.is_ok(),
                    "防窺的內容影響了結果：\n{source:?}\n{other:?}\n把 {range:?} 換成 {new:?}"
                );
            }
        }
    }
    assert!(worlds > least, "另一種內容太少：{worlds}");
    assert!(accepted > least, "通過的修改太少：{accepted}");
    assert!(refused > least, "被拒絕的修改太少：{refused}");
}

#[test]
fn outcomes_never_depend_on_the_private_content() {
    explore(0..1_500);
}

#[test]
#[ignore = "改防窺規則或局部修改的檢查時才跑，要十分鐘左右"]
fn outcomes_never_depend_on_the_private_content_at_length() {
    let rounds = std::env::var("VOILE_ROUNDS").map(|rounds| rounds.parse().unwrap());
    let share = rounds.unwrap_or(1_200_000) / WORKERS;
    thread::scope(|scope| {
        for worker in 0..WORKERS {
            scope.spawn(move || explore(worker * share..(worker + 1) * share));
        }
    });
}

#[test]
fn counterexamples_found_at_length_stay_refused() {
    let cases = [
        ("```>!p!<\n字\n```\n", "```>!`!<\n字\n```\n", "字", "w"),
        (
            "|---|---|\n  \n```\n>!](!< | \\",
            "|---|---|\n  \n```\n>!a\\!< | \\",
            "-",
            "\n```\n字",
        ),
        (
            "[a]: b\n\n**>!![!< （已遮蔽）>!][a]!<w\n",
            "[a]: b\n\n**>!]!<w\n",
            "[a]",
            "a",
        ),
        ("\\`>!a\\a\\!< ``>!&amp;!<", "\\`>!``c`!<", "\\", ""),
        (
            "字 >!][|!<\n- |---|---|\n",
            "字 >!](!<\n- |---|---|\n",
            "- |---|---|",
            "- |---|",
        ),
        (">!|!<\n> >!`[!<w字`", ">!`!<\n> >!`[!<w字`", ">!", "\n>>!"),
        (
            "w\n\n[a]: b\n![w>!p!<\n",
            "w\n\n[a]: b\n![w>!][a][!<\n",
            "\n\n[",
            "\n- [",
        ),
        ("字 >!p!<\n\r尾\n", "字 >!`!<\n\r尾\n", "尾", "w"),
    ];
    for (source, other, old, new) in cases {
        assert_eq!(redact(source), redact(other), "{source:?}");
        for text in [source, other] {
            let masked = Masked::new(text);
            let start = masked.text().find(old).unwrap();
            let range = SourceRange::new(start, start + old.len());
            assert!(masked.replace(range, new).is_err(), "{text:?}");
        }
    }
}

#[test]
fn text_that_only_looks_concealed_is_treated_like_private_content() {
    let source = "w>![)!<<b>-->](>!（已遮蔽）!< )``\n";
    let other = "w>!<x ]!<<b>-->](>!（已遮蔽）!< )``\n";
    let [real, plain] = [source, other].map(Masked::new);
    assert_eq!(real.text(), plain.text());
    assert_ne!(real.hidden.len(), plain.hidden.len());
    let start = real.text().rfind("（").unwrap();
    for range in [
        SourceRange::new(start, start),
        SourceRange::new(start, start + 3),
    ] {
        assert_eq!(real.covers_private(range), plain.covers_private(range));
        assert!(real.replace(range, "").is_err() && plain.replace(range, "").is_err());
    }
}
