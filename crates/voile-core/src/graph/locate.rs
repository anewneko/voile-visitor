use std::ops::Range;

pub(super) fn inline_destination(
    text: &str,
    inner_end: usize,
    span_end: usize,
    dest: &str,
) -> Option<(Range<usize>, bool)> {
    let region = text.get(inner_end..span_end)?;
    let opener = region.find("](")?;
    destination_at(text, inner_end + opener + 2, span_end, dest)
}

pub(super) fn definition_destination(
    text: &str,
    span: Range<usize>,
    dest: &str,
) -> Option<(Range<usize>, bool)> {
    let bytes = text.as_bytes();
    let mut index = span.start;
    while index + 1 < span.end {
        match bytes[index] {
            b'\\' => index += 2,
            b']' if bytes[index + 1] == b':' => {
                return destination_at(text, index + 2, span.end, dest);
            }
            _ => index += 1,
        }
    }
    None
}

fn destination_at(
    text: &str,
    from: usize,
    limit: usize,
    dest: &str,
) -> Option<(Range<usize>, bool)> {
    let bytes = text.as_bytes();
    let mut start = from;
    while start < limit && matches!(bytes[start], b' ' | b'\t' | b'\n' | b'\r') {
        start += 1;
    }
    let (range, angled) = if bytes.get(start) == Some(&b'<') {
        (
            angled_end(bytes, start + 1, limit).map(|end| start + 1..end)?,
            true,
        )
    } else {
        (start..bare_end(bytes, start, limit), false)
    };
    (unescape(text.get(range.clone())?) == dest).then_some((range, angled))
}

fn angled_end(bytes: &[u8], from: usize, limit: usize) -> Option<usize> {
    let mut index = from;
    while index < limit {
        match bytes[index] {
            b'\\' => index += 2,
            b'>' => return Some(index),
            b'<' | b'\n' | b'\r' => return None,
            _ => index += 1,
        }
    }
    None
}

fn bare_end(bytes: &[u8], from: usize, limit: usize) -> usize {
    let mut depth = 0usize;
    let mut index = from;
    while index < limit {
        match bytes[index] {
            b'\\' if bytes.get(index + 1).is_some_and(u8::is_ascii_punctuation) => index += 2,
            byte if byte <= b' ' || byte == 0x7f => break,
            b'(' => {
                depth += 1;
                index += 1;
            }
            b')' if depth == 0 => break,
            b')' => {
                depth -= 1;
                index += 1;
            }
            _ => index += 1,
        }
    }
    index.min(limit)
}

pub(super) fn unescape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\'
            && let Some(&next) = chars.peek()
            && next.is_ascii_punctuation()
        {
            out.push(next);
            chars.next();
            continue;
        }
        out.push(c);
    }
    out
}
