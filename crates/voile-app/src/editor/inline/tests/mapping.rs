use crate::editor::inline::display::{Bias, Part};
use crate::editor::inline::state::{Action, Inline};

const MIXED: &str = "前**粗體**與*斜 italic*、`code`、[連結](a.md) 和 a\\*b 結尾 >!密 *碼*!<";

fn shown(source: &str, cursor: usize) -> String {
    Inline::at(source, cursor).display().text
}

#[test]
fn markers_hide_until_the_cursor_touches_the_span() {
    let source = "前**粗**後";
    assert_eq!(shown(source, 0), "前粗後");
    assert_eq!(shown(source, 3), "前**粗**後");
    assert_eq!(shown(source, 5), "前**粗**後");
    assert_eq!(shown(source, 8), "前**粗**後");
    assert_eq!(shown(source, 10), "前**粗**後");
    assert_eq!(shown(source, source.len()), "前粗後");
}

#[test]
fn links_show_only_their_text_while_hidden() {
    let source = "看[文件](a.md)吧";
    assert_eq!(shown(source, 0), "看文件吧");
    assert_eq!(shown(source, 3), source);
    let code = "用 `x*y` 算";
    assert_eq!(shown(code, 0), "用 x*y 算");
}

#[test]
fn every_reachable_source_position_round_trips_through_the_display() {
    let atomic: Vec<_> = Inline::at(MIXED, 0)
        .display()
        .chunks
        .into_iter()
        .filter(|chunk| chunk.part == Part::Atomic)
        .map(|chunk| chunk.source)
        .collect();
    for (offset, _) in MIXED.char_indices().chain([(MIXED.len(), ' ')]) {
        if atomic
            .iter()
            .any(|range| range.start < offset && offset < range.end)
        {
            continue;
        }
        let display = Inline::at(MIXED, offset).display();
        let at = display.display_of(offset);
        let back = [Bias::Before, Bias::After].map(|bias| display.source_of(at, bias));
        assert!(back.contains(&offset), "{offset} → {at} → {back:?}");
    }
}

#[test]
fn arrows_walk_the_whole_paragraph_and_back() {
    let mut inline = Inline::at(MIXED, 0);
    let mut visited = vec![0];
    while inline.cursor() < MIXED.len() {
        inline.perform(Action::Right {
            select: false,
            word: false,
        });
        let last = *visited.last().unwrap();
        assert!(inline.cursor() > last, "右移卡在 {last}");
        visited.push(inline.cursor());
    }
    let steps = visited.len();
    while inline.cursor() > 0 {
        let before = inline.cursor();
        inline.perform(Action::Left {
            select: false,
            word: false,
        });
        assert!(inline.cursor() < before, "左移卡在 {before}");
    }
    assert!(steps > MIXED.chars().count() / 2, "{visited:?}");
}

#[test]
fn stepping_into_a_span_stops_on_each_side_of_its_markers() {
    let source = "a**粗**b";
    let mut inline = Inline::at(source, 0);
    let mut stops = Vec::new();
    for _ in 0..7 {
        inline.perform(Action::Right {
            select: false,
            word: false,
        });
        stops.push(inline.cursor());
    }
    assert_eq!(stops, vec![1, 2, 3, 6, 7, 8, 9]);
}

#[test]
fn word_motion_treats_a_chinese_run_as_one_word() {
    let source = "今天很**開心**，hello 世界";
    let mut inline = Inline::at(source, 0);
    inline.perform(Action::Right {
        select: false,
        word: true,
    });
    assert_eq!(&source[..inline.cursor()], "今天很**開心");
    let mut inline = Inline::at(source, source.len());
    inline.perform(Action::Left {
        select: false,
        word: true,
    });
    assert_eq!(&source[inline.cursor()..], "世界");
}

#[test]
fn preedit_is_shown_at_the_caret_without_touching_the_source() {
    let source = "前**粗**後";
    let mut inline = Inline::at(source, 8);
    inline.perform(Action::Preedit("ㄊㄞ".to_owned(), Some(6..6)));
    let display = inline.display();
    assert_eq!(display.text, "前**粗ㄊㄞ**後");
    assert_eq!(inline.source(), source);
    assert_eq!(inline.caret(), "前**粗".len() + 6);
    let preedit = display
        .chunks
        .iter()
        .find(|chunk| chunk.part == Part::Preedit)
        .unwrap();
    assert_eq!(&display.text[preedit.display.clone()], "ㄊㄞ");
}
