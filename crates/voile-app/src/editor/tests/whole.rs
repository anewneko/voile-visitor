use std::sync::Arc;

use iced::widget::text_editor::{Action, Cursor, Edit, Motion, Position};
use voile_core::document::Document;

use super::Fixture;
use crate::editor::Message;

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % sides as u64).expect("骰子的面數很小")
    }
}

const SOURCES: [&str; 6] = [
    "---\ntags: [a]\n---\n# 標題\n\n段落 **粗體**\n\n- 甲\n- 乙\n",
    "# 標題\r\n\r\n段落\r\n\r\n| a | b |\r\n|---|---|\r\n| 1 | 2 |\r\n",
    "甲\r\n乙\n丙\r\n\n丁\n\r\n戊",
    "\u{feff}# 標題\n\n結尾沒有換行",
    "甲\r乙\r丙",
    "",
];

fn in_step(fixture: &Fixture, bom: usize, what: &str) -> Result<(), String> {
    let source = fixture.document.source();
    let (range, text, _) = fixture.state.editing().expect("一直在編輯");
    if (range.start, range.end) == (bom, source.len()) && text == source[bom..] {
        Ok(())
    } else {
        Err(format!("{what} → 文件 {source:?}、編輯框 {text:?}"))
    }
}

fn step(dice: &mut Dice) -> Message {
    let backward = dice.roll(2) == 0;
    match dice.roll(17) {
        12 => return Message::DeleteWord { backward },
        13 => return Message::Indent { outdent: backward },
        14 => return Message::Undo,
        15 => return Message::Redo,
        16 => return Message::TogglePrivate,
        _ => {}
    }
    Message::Action(match dice.roll(12) {
        0 => Action::Edit(Edit::Enter),
        1 => Action::Edit(Edit::Paste(Arc::new("貼\n上\r\n去".to_owned()))),
        2 | 3 => Action::Edit(Edit::Backspace),
        4 | 5 => Action::Edit(Edit::Delete),
        6 => Action::Select(Motion::Down),
        7 => Action::Select(Motion::Left),
        8 => Action::Move(Motion::Up),
        9 => Action::Move(Motion::Right),
        10 => Action::Move(Motion::DocumentStart),
        _ => Action::Edit(Edit::Insert('字')),
    })
}

fn survives(source: &str, seed: u64) -> Result<(), String> {
    let mut fixture = Fixture::new(source);
    let mut dice = Dice(seed * 7919 + 1);
    fixture.state.open_whole(&fixture.document, 0, false);
    let bom = source.len() - source.trim_start_matches('\u{feff}').len();
    for index in 0..40 {
        let before = fixture.document.source().to_owned();
        let message = step(&mut dice);
        fixture.send(message.clone());
        in_step(
            &fixture,
            bom,
            &format!("種子 {seed} 第 {index} 步 {message:?}：{before:?}"),
        )?;
    }
    let edited = fixture.document.source().to_owned();
    let mut steps = 0;
    while fixture.state.history.len() > 0 {
        fixture.send(Message::Undo);
        in_step(&fixture, bom, &format!("種子 {seed} 復原"))?;
        steps += 1;
    }
    for _ in 0..steps {
        fixture.send(Message::Redo);
        in_step(&fixture, bom, &format!("種子 {seed} 重做"))?;
    }
    if fixture.document.source() != edited {
        return Err(format!("種子 {seed} 重做後不同"));
    }
    while fixture.state.history.len() > 0 {
        fixture.send(Message::Undo);
    }
    if fixture.document.source() == source {
        Ok(())
    } else {
        Err(format!(
            "種子 {seed} 復原後不同：{:?}",
            fixture.document.source()
        ))
    }
}

#[test]
fn random_edits_undo_and_redo_keep_the_document_and_the_editor_in_step() {
    let failures: Vec<String> = SOURCES
        .iter()
        .flat_map(|source| (1..200).filter_map(|seed| survives(source, seed).err()))
        .collect();
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn other_line_endings_are_left_alone() {
    let source = "\u{feff}甲\r\n乙\n丙\r\n\r\n丁\n戊";
    let mut fixture = Fixture::new(source);
    let at = source.find('丙').expect("找得到");
    fixture.state.open_whole(&fixture.document, at, false);
    fixture.act(Action::Edit(Edit::Insert('新')));
    fixture.act(Action::Edit(Edit::Enter));
    let ending = Document::new(source)
        .line_ending()
        .normalize("\n")
        .into_owned();
    assert_eq!(
        fixture.document.source(),
        source.replace('丙', &format!("新{ending}丙"))
    );
    let (_, _, cursor) = fixture.state.editing().expect("在編輯");
    let expected = Cursor {
        position: Position { line: 3, column: 0 },
        selection: None,
    };
    assert_eq!(cursor, expected);
}
