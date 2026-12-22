use iced::widget::text_editor::{Action as EditorAction, Edit, Motion};

use super::display::Bias;
use super::state::{Action, Inline};
use crate::editor::position;

pub(crate) fn adapt(inline: &Inline, action: EditorAction) -> Vec<Action> {
    match action {
        EditorAction::Move(motion) => moved(inline, motion, false),
        EditorAction::Select(motion) => moved(inline, motion, true),
        EditorAction::SelectWord => vec![Action::SelectWord {
            display: inline.display().display_of(inline.cursor()),
            bias: Bias::After,
        }],
        EditorAction::SelectLine => {
            let (start, end) = line_edges(inline);
            vec![
                Action::Seek {
                    source: start,
                    select: false,
                },
                Action::Seek {
                    source: end,
                    select: true,
                },
            ]
        }
        EditorAction::SelectAll => vec![Action::SelectAll],
        EditorAction::Edit(edit) => vec![match edit {
            Edit::Insert(c) => Action::Insert(c.to_string()),
            Edit::Enter => Action::Insert("\n".to_owned()),
            Edit::Paste(text) => Action::Paste(text.as_ref().clone()),
            Edit::Backspace => Action::Backspace,
            Edit::Delete => Action::Delete,
            Edit::Indent => Action::Indent { outdent: false },
            Edit::Unindent => Action::Indent { outdent: true },
        }],
        EditorAction::Click(_) | EditorAction::Drag(_) | EditorAction::Scroll { .. } => Vec::new(),
    }
}

fn moved(inline: &Inline, motion: Motion, select: bool) -> Vec<Action> {
    let seek = |source| Action::Seek { source, select };
    vec![match motion {
        Motion::Left => Action::Left {
            select,
            word: false,
        },
        Motion::Right => Action::Right {
            select,
            word: false,
        },
        Motion::WordLeft => Action::Left { select, word: true },
        Motion::WordRight => Action::Right { select, word: true },
        Motion::Up => vertical(inline, false, select),
        Motion::Down => vertical(inline, true, select),
        Motion::Home => seek(line_edges(inline).0),
        Motion::End => seek(line_edges(inline).1),
        Motion::PageUp | Motion::DocumentStart => seek(0),
        Motion::PageDown | Motion::DocumentEnd => seek(inline.source().len()),
    }]
}

fn line_edges(inline: &Inline) -> (usize, usize) {
    let lines = position::lines_of(inline.source());
    let at = position::position_at(&lines, inline.cursor());
    let line = lines[at.line];
    (line.start, line.start + line.text)
}

fn vertical(inline: &Inline, down: bool, select: bool) -> Action {
    let source = inline.source();
    let lines = position::lines_of(source);
    let at = position::position_at(&lines, inline.cursor());
    let target = if down {
        Some(at.line + 1).filter(|&line| line < lines.len())
    } else {
        at.line.checked_sub(1)
    };
    let Some(target) = target else {
        return Action::Vertical {
            down,
            select,
            target: None,
        };
    };
    let current = lines[at.line];
    let chars = position::char_column(
        &source[current.start..current.start + current.text],
        at.column,
    );
    let line = lines[target];
    let column = position::byte_column(&source[line.start..line.start + line.text], chars);
    Action::Seek {
        source: line.start + column,
        select,
    }
}
