const FULL: usize = 1000;
const ENOUGH: usize = 500;
const SHORTEST: usize = 2;
const SHORTEST_ASCII: usize = 3;

pub(super) fn likeness(a: &str, b: &str) -> Option<usize> {
    let (a, b) = (letters(a), letters(b));
    if a.is_empty() || b.is_empty() {
        return None;
    }
    let score = if a == b {
        FULL
    } else {
        by_edits(&a, &b)
            .max(by_pairs(&a, &b))
            .max(by_containing(&a, &b))
    };
    (score >= ENOUGH).then_some(score)
}

fn letters(text: &str) -> Vec<char> {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn by_edits(a: &[char], b: &[char]) -> usize {
    let longest = a.len().max(b.len());
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let replaced = diagonal + usize::from(x != y);
            diagonal = row[j + 1];
            row[j + 1] = replaced.min(row[j] + 1).min(diagonal + 1);
        }
    }
    (longest - row[b.len()]) * FULL / longest
}

fn by_pairs(a: &[char], b: &[char]) -> usize {
    let total = a.len() + b.len() - 2;
    if total == 0 {
        return 0;
    }
    let mut rest: Vec<&[char]> = b.windows(2).collect();
    let shared = a
        .windows(2)
        .filter(|pair| {
            let found = rest.iter().position(|other| other == pair);
            found.map(|at| rest.swap_remove(at)).is_some()
        })
        .count();
    shared * 2 * FULL / total
}

fn by_containing(a: &[char], b: &[char]) -> usize {
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    let least = if short.iter().all(char::is_ascii) {
        SHORTEST_ASCII
    } else {
        SHORTEST
    };
    if short.len() < least || !long.windows(short.len()).any(|part| part == short) {
        return 0;
    }
    ENOUGH + ENOUGH * short.len() / long.len()
}

#[cfg(test)]
mod tests {
    use super::likeness;

    #[test]
    fn separators_and_case_do_not_matter() {
        assert_eq!(likeness("Setup Guide", "setup-guide"), Some(1000));
        assert_eq!(likeness("安裝 指南", "安裝指南"), Some(1000));
    }

    #[test]
    fn close_names_score_higher_than_distant_ones() {
        let near = likeness("安裝指南", "安裝指南二").unwrap();
        let far = likeness("安裝指南", "安裝方式").unwrap();
        assert!(near > far);
        assert!(likeness("會議", "2026-12-24 會議").is_some());
        assert!(likeness("會議 2026", "2026 會議").is_some());
    }

    #[test]
    fn unrelated_or_empty_names_do_not_match() {
        assert_eq!(likeness("安裝指南", "購物清單"), None);
        assert_eq!(likeness("a", "alphabet"), None);
        assert_eq!(likeness("", ""), None);
        assert_eq!(likeness("---", "安裝"), None);
        assert_eq!(likeness("甲", "乙"), None);
    }
}
