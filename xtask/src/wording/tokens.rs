#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Token {
    Word(String),
    Mark(char),
    Text(String),
}

#[derive(Debug)]
pub(super) struct Spanned {
    pub(super) token: Token,
    pub(super) line: usize,
}

pub(super) fn tokens(source: &str) -> Vec<Spanned> {
    let mut reader = Reader {
        chars: source.chars().collect(),
        pos: 0,
        line: 1,
    };
    let mut found = Vec::new();
    while let Some(c) = reader.peek(0) {
        let line = reader.line;
        let token = match c {
            '/' if reader.peek(1) == Some('/') => {
                reader.take_while(|c| c != '\n');
                None
            }
            '/' if reader.peek(1) == Some('*') => {
                reader.block_comment();
                None
            }
            '"' => Some(Token::Text(reader.quoted('"'))),
            '\'' if reader.starts_char() => Some(Token::Text(reader.quoted('\''))),
            c if c.is_alphanumeric() || c == '_' => reader.word(),
            c if c.is_whitespace() => {
                reader.next();
                None
            }
            c => {
                reader.next();
                Some(Token::Mark(c))
            }
        };
        if let Some(token) = token {
            found.push(Spanned { token, line });
        }
    }
    found
}

struct Reader {
    chars: Vec<char>,
    pos: usize,
    line: usize,
}

impl Reader {
    fn peek(&self, offset: usize) -> Option<char> {
        self.chars.get(self.pos + offset).copied()
    }

    fn next(&mut self) -> Option<char> {
        let c = self.peek(0)?;
        self.pos += 1;
        if c == '\n' {
            self.line += 1;
        }
        Some(c)
    }

    fn take_while(&mut self, wanted: impl Fn(char) -> bool) -> String {
        let mut taken = String::new();
        while let Some(c) = self.peek(0).filter(|c| wanted(*c)) {
            taken.push(c);
            self.next();
        }
        taken
    }

    fn block_comment(&mut self) {
        let mut depth = 0_usize;
        while let Some(c) = self.next() {
            match (c, self.peek(0)) {
                ('/', Some('*')) => {
                    self.next();
                    depth += 1;
                }
                ('*', Some('/')) => {
                    self.next();
                    depth -= 1;
                    if depth == 0 {
                        return;
                    }
                }
                _ => {}
            }
        }
    }

    fn starts_char(&self) -> bool {
        self.peek(1) == Some('\\') || self.peek(2) == Some('\'')
    }

    fn quoted(&mut self, quote: char) -> String {
        self.next();
        let mut text = String::new();
        while let Some(c) = self.next() {
            if c == quote {
                break;
            }
            text.push(c);
            if c == '\\' {
                text.extend(self.next());
            }
        }
        text
    }

    fn word(&mut self) -> Option<Token> {
        let word = self.take_while(|c| c.is_alphanumeric() || c == '_');
        let raw = matches!(word.as_str(), "r" | "br" | "cr");
        match self.peek(0) {
            Some('"' | '#') if raw => self.raw_text(),
            Some('"') if matches!(word.as_str(), "b" | "c") => Some(Token::Text(self.quoted('"'))),
            _ => Some(Token::Word(word)),
        }
    }

    fn raw_text(&mut self) -> Option<Token> {
        let hashes = self.take_while(|c| c == '#').len();
        if self.peek(0) != Some('"') {
            return None;
        }
        self.next();
        let mut text = String::new();
        while let Some(c) = self.next() {
            if c == '"' && (0..hashes).all(|offset| self.peek(offset) == Some('#')) {
                self.pos += hashes;
                break;
            }
            text.push(c);
        }
        Some(Token::Text(text))
    }
}
