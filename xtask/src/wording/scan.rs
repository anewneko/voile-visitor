use super::tokens::{Spanned, Token, tokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    Code,
    Internal,
    ErrorAttribute,
    Display,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Literal {
    pub(super) line: usize,
    pub(super) text: String,
    pub(super) place: Place,
}

#[derive(Debug, Default)]
pub(super) struct Scanned {
    pub(super) literals: Vec<Literal>,
    pub(super) test_modules: Vec<String>,
}

pub(super) fn scan(source: &str) -> Scanned {
    let tokens = tokens(source);
    let mut scanned = Scanned::default();
    let mut display_end = 0;
    let mut at = 0;
    while at < tokens.len() {
        if starts(&tokens[at..], &["#", "[", "cfg", "(", "test", ")", "]"]) {
            let end = item_end(&tokens, at + 7);
            scanned
                .test_modules
                .extend(declared_module(&tokens[at + 7..end]));
            at = end;
            continue;
        }
        if starts(&tokens[at..], &["#", "[", "error", "("]) {
            let end = group_end(&tokens, at + 3);
            collect(&tokens[at..end], Place::ErrorAttribute, &mut scanned);
            at = end;
            continue;
        }
        if at >= display_end && starts(&tokens[at..], &["impl"]) {
            display_end = display_body_end(&tokens, at).unwrap_or(display_end);
        }
        if starts(&tokens[at..], &["localized", "!", "{"]) {
            display_end = group_end(&tokens, at + 2);
        }
        let place = if is_internal(&tokens[..at]) {
            Place::Internal
        } else if at < display_end {
            Place::Display
        } else {
            Place::Code
        };
        collect(&tokens[at..=at], place, &mut scanned);
        at += 1;
    }
    scanned
}

pub(super) fn is_chinese(text: &str) -> bool {
    text.chars().any(
        |c| matches!(c, '\u{3000}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ff00}'..='\u{ffef}'),
    )
}

fn collect(tokens: &[Spanned], place: Place, scanned: &mut Scanned) {
    for Spanned { token, line } in tokens {
        if let Token::Text(text) = token
            && is_chinese(text)
        {
            scanned.literals.push(Literal {
                line: *line,
                text: text.clone(),
                place,
            });
        }
    }
}

fn is(token: &Token, wanted: &str) -> bool {
    match token {
        Token::Word(word) => word == wanted,
        Token::Mark(mark) => wanted.chars().eq([*mark]),
        Token::Text(_) => false,
    }
}

fn starts(tokens: &[Spanned], wanted: &[&str]) -> bool {
    tokens.len() >= wanted.len()
        && tokens
            .iter()
            .zip(wanted)
            .all(|(spanned, wanted)| is(&spanned.token, wanted))
}

fn is_internal(before: &[Spanned]) -> bool {
    const LEADS: [&[&str]; 2] = [&[".", "expect", "("], &["reason", "="]];
    LEADS.iter().any(|lead| {
        before.len() >= lead.len() && starts(&before[before.len() - lead.len()..], lead)
    })
}

fn group_end(tokens: &[Spanned], open: usize) -> usize {
    let mut depth = 0_usize;
    for (index, spanned) in tokens.iter().enumerate().skip(open) {
        match spanned.token {
            Token::Mark('(' | '[' | '{') => depth += 1,
            Token::Mark(')' | ']' | '}') => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return index + 1;
                }
            }
            _ => {}
        }
    }
    tokens.len()
}

fn item_end(tokens: &[Spanned], start: usize) -> usize {
    let mut at = start;
    while at < tokens.len() {
        match tokens[at].token {
            Token::Mark(';') => return at + 1,
            Token::Mark('{') => return group_end(tokens, at),
            Token::Mark('(' | '[') => at = group_end(tokens, at),
            _ => at += 1,
        }
    }
    tokens.len()
}

fn declared_module(item: &[Spanned]) -> Option<String> {
    let at = item.iter().position(|spanned| is(&spanned.token, "mod"))?;
    match item.get(at + 1..)? {
        [
            Spanned {
                token: Token::Word(name),
                ..
            },
            end,
        ] if is(&end.token, ";") => Some(name.clone()),
        _ => None,
    }
}

fn display_body_end(tokens: &[Spanned], start: usize) -> Option<usize> {
    let open = start
        + tokens[start..]
            .iter()
            .position(|spanned| matches!(spanned.token, Token::Mark('{' | ';')))?;
    let names_display = tokens[start..open]
        .windows(2)
        .any(|pair| is(&pair[0].token, "Display") && is(&pair[1].token, "for"));
    names_display.then(|| group_end(tokens, open))
}
