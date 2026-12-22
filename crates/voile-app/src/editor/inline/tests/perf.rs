use std::fmt::Write;
use std::time::{Duration, Instant};

use iced::Event;
use iced::keyboard::{self, Key, Location, Modifiers, key};

use super::lab::Lab;
use crate::editor::inline::state::{Action, Inline};

pub(in crate::editor) fn paragraph(chars: usize) -> String {
    let mut source = String::new();
    let mut index = 0;
    while source.chars().count() < chars {
        let _ = match index % 4 {
            0 => write!(source, "第{index}句有**粗體**與文字，"),
            1 => write!(source, "*italic {index}* mixed 中英，"),
            2 => write!(source, "`code_{index}` 行內程式碼，"),
            _ => write!(source, "[連結{index}](a.md) 一般文字。"),
        };
        index += 1;
    }
    source
}

fn typing_key(text: &str) -> Event {
    Event::Keyboard(keyboard::Event::KeyPressed {
        key: Key::Character(text.into()),
        modified_key: Key::Character(text.into()),
        physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
        location: Location::Standard,
        modifiers: Modifiers::empty(),
        text: Some(text.into()),
        repeat: false,
    })
}

fn median(mut samples: Vec<Duration>) -> Duration {
    samples.sort();
    samples[samples.len() / 2]
}

#[test]
#[ignore = "效能量測：cargo test --release -p voile-app inline_perf -- --ignored --nocapture"]
fn inline_perf_typing_in_long_paragraphs() {
    for chars in [500, 2000, 5000, 10000] {
        let source = paragraph(chars);
        let middle = source
            .char_indices()
            .map(|(index, _)| index)
            .find(|&index| index >= source.len() / 2 && !source[index..].starts_with('*'))
            .unwrap_or(0);
        let mut model = Vec::new();
        let mut inline = Inline::at(&source, middle);
        for _ in 0..30 {
            let started = Instant::now();
            inline.perform(Action::Insert("字".to_owned()));
            model.push(started.elapsed());
        }
        let mut lab = Lab::new(Inline::at(&source, middle));
        lab.click(iced::Point::new(30.0, 40.0));
        let mut frame = Vec::new();
        for _ in 0..30 {
            let started = Instant::now();
            lab.events(&[typing_key("a")]);
            lab.events(&[]);
            frame.push(started.elapsed());
        }
        println!(
            "{chars} 字（{} 位元組）：模型 {:?}／鍵，含排版重建 {:?}／鍵",
            source.len(),
            median(model),
            median(frame)
        );
    }
}
