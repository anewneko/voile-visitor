use std::ops::Range;
use std::str::FromStr;
use std::sync::LazyLock;

use iced::{Color, color};
use two_face::re_exports::syntect::easy::ScopeRangeIterator;
use two_face::re_exports::syntect::highlighting::{
    self, FontStyle, Highlighter, ScopeSelectors, StyleModifier, ThemeItem, ThemeSettings,
};
use two_face::re_exports::syntect::parsing::{ParseState, ScopeStack, SyntaxReference, SyntaxSet};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Token {
    pub color: Color,
    pub italic: bool,
}

pub(crate) struct Rule {
    pub scopes: &'static str,
    pub dark: Color,
    pub light: Color,
    pub italic: bool,
}

pub(crate) const RULES: [Rule; 7] = [
    Rule {
        scopes: "comment, punctuation.definition.comment",
        dark: color!(0xa7_96_aa),
        light: color!(0x6e_5a_70),
        italic: true,
    },
    Rule {
        scopes: "keyword, storage, keyword.operator.word",
        dark: color!(0xf2_8f_a3),
        light: color!(0x90_2e_47),
        italic: false,
    },
    Rule {
        scopes: "string, constant.character, markup.raw",
        dark: color!(0xa9_d7_a0),
        light: color!(0x2e_6b_35),
        italic: false,
    },
    Rule {
        scopes: "constant.numeric, constant.language, constant.other, support.constant, variable.other.constant",
        dark: color!(0xf3_cf_72),
        light: color!(0x8a_53_00),
        italic: false,
    },
    Rule {
        scopes: "entity.name.function, support.function, variable.function, meta.function-call",
        dark: color!(0xc9_b3_f5),
        light: color!(0x5b_3a_8c),
        italic: false,
    },
    Rule {
        scopes: "entity.name.type, entity.name.class, entity.name.struct, entity.name.enum, entity.name.trait, support.type, support.class, entity.other.inherited-class, storage.type.numeric",
        dark: color!(0x8e_d1_dc),
        light: color!(0x1d_64_70),
        italic: false,
    },
    Rule {
        scopes: "entity.name.tag, entity.other.attribute-name, markup.heading, meta.attribute, entity.name.section",
        dark: color!(0xf5_b0_7a),
        light: color!(0x9a_45_12),
        italic: false,
    },
];

static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(two_face::syntax::extra_no_newlines);
static DARK: LazyLock<highlighting::Theme> = LazyLock::new(|| theme(true));
static LIGHT: LazyLock<highlighting::Theme> = LazyLock::new(|| theme(false));

fn theme(dark: bool) -> highlighting::Theme {
    let scopes = RULES
        .iter()
        .filter_map(|rule| {
            let scope = ScopeSelectors::from_str(rule.scopes).ok()?;
            let [r, g, b, a] = if dark { rule.dark } else { rule.light }.into_rgba8();
            Some(ThemeItem {
                scope,
                style: StyleModifier {
                    foreground: Some(highlighting::Color { r, g, b, a }),
                    background: None,
                    font_style: rule.italic.then_some(FontStyle::ITALIC),
                },
            })
        })
        .collect();
    highlighting::Theme {
        name: None,
        author: None,
        settings: ThemeSettings::default(),
        scopes,
    }
}

pub(crate) struct Stream {
    highlighter: Highlighter<'static>,
    state: ParseState,
    stack: ScopeStack,
}

impl Stream {
    pub(crate) fn new(token: &str, dark: bool) -> Option<Self> {
        let syntax: &SyntaxReference = SYNTAXES.find_syntax_by_token(token)?;
        let theme: &'static highlighting::Theme = if dark { &DARK } else { &LIGHT };
        Some(Self {
            highlighter: Highlighter::new(theme),
            state: ParseState::new(syntax),
            stack: ScopeStack::new(),
        })
    }

    pub(crate) fn line(&mut self, line: &str) -> Vec<(Range<usize>, Option<Token>)> {
        let ops = self.state.parse_line(line, &SYNTAXES).unwrap_or_default();
        let mut tokens = Vec::new();
        for (range, op) in ScopeRangeIterator::new(&ops, line) {
            let _ = self.stack.apply(op);
            if range.is_empty() {
                continue;
            }
            let style = self.highlighter.style_mod_for_stack(&self.stack.scopes);
            tokens.push((range, token(style)));
        }
        tokens
    }
}

fn token(style: StyleModifier) -> Option<Token> {
    let foreground = style.foreground?;
    Some(Token {
        color: Color::from_rgba8(
            foreground.r,
            foreground.g,
            foreground.b,
            f32::from(foreground.a) / 255.0,
        ),
        italic: style
            .font_style
            .is_some_and(|style| style.contains(FontStyle::ITALIC)),
    })
}
