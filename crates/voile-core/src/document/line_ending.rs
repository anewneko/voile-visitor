use std::borrow::Cow;

/// 換行格式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LineEnding {
    /// `\n`。
    #[default]
    Lf,
    /// `\r\n`。
    CrLf,
}

impl LineEnding {
    /// 判斷文字的主要換行格式：`\r\n` 多於單獨的 `\n` 時為 [`LineEnding::CrLf`]，
    /// 否則（含沒有換行）為 [`LineEnding::Lf`]。
    pub fn detect(text: &str) -> Self {
        let bytes = text.as_bytes();
        let mut crlf = 0usize;
        let mut lf = 0usize;
        for (index, byte) in bytes.iter().enumerate() {
            if *byte == b'\n' {
                if index > 0 && bytes[index - 1] == b'\r' {
                    crlf += 1;
                } else {
                    lf += 1;
                }
            }
        }
        if crlf > lf { Self::CrLf } else { Self::Lf }
    }

    /// 換行字元本身。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lf => "\n",
            Self::CrLf => "\r\n",
        }
    }

    /// 把 `text` 中所有的 `\n` 與 `\r\n` 統一成這個換行格式；單獨的 `\r` 不動。
    ///
    /// 編輯介面送出新文字前可用它讓新增的行與原檔一致。
    /// 注意：對整段文字使用時，段內原本不同格式的換行也會被改掉。
    pub fn normalize(self, text: &str) -> Cow<'_, str> {
        if !needs_normalize(self, text) {
            return Cow::Borrowed(text);
        }
        let mut result = String::with_capacity(text.len() + text.len() / 16);
        let mut rest = text;
        while let Some(index) = rest.find('\n') {
            let line = &rest[..index];
            result.push_str(line.strip_suffix('\r').unwrap_or(line));
            result.push_str(self.as_str());
            rest = &rest[index + 1..];
        }
        result.push_str(rest);
        Cow::Owned(result)
    }
}

fn needs_normalize(target: LineEnding, text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.iter().enumerate().any(|(index, byte)| {
        let after_cr = index > 0 && bytes[index - 1] == b'\r';
        *byte == b'\n'
            && match target {
                LineEnding::Lf => after_cr,
                LineEnding::CrLf => !after_cr,
            }
    })
}
