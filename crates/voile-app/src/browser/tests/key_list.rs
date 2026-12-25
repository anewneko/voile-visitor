use iced::Rectangle;
use iced_test::selector::Candidate;
use iced_test::simulator::Simulator;

use super::harness::Harness;
use super::search::settings;
use crate::browser::Message;
use crate::browser::settings::{KEYS, Section, SettingsMessage};

type Place = (String, Rectangle);

fn places(width: f32) -> (Vec<Place>, Rectangle) {
    let mut harness = Harness::new(&[]);
    harness.send(Message::Settings(SettingsMessage::Open(Section::Keys)));
    let mut ui = Simulator::with_size(settings(), (width, 3000.0), harness.browser.view());
    let mut texts = Vec::new();
    let mut dialog = Rectangle::default();
    let _ = ui.find(|candidate: Candidate<'_>| -> Option<()> {
        match candidate {
            Candidate::Text {
                content, bounds, ..
            } => texts.push((content.to_owned(), bounds)),
            Candidate::Scrollable { bounds, .. } => dialog = bounds,
            _ => {}
        }
        None
    });
    let first = texts
        .iter()
        .position(|(text, _)| text == "檔案與分頁")
        .expect("有第一組");
    (texts.split_off(first), dialog)
}

#[test]
fn names_and_keys_line_up_in_wide_and_narrow_windows() {
    for width in [1000.0, 620.0] {
        let (texts, dialog) = places(width);
        let mut texts = texts.into_iter();
        let mut next = |wanted: &str| {
            let (text, place) = texts.next().expect("還有文字");
            assert_eq!(text, wanted, "{width}");
            place
        };
        let mut left = None;
        let mut bottom = 0.0;
        for group in KEYS {
            let title = next(&group.title.to_string());
            assert!(title.y - bottom >= 28.0, "{} 太擠", group.title);
            let mut centers = Vec::new();
            for shortcut in group.shortcuts {
                let name = next(&shortcut.action.to_string());
                assert!(name.height < 20.0, "{} 換行了：{name:?}", shortcut.action);
                let mut keys = Vec::new();
                for (index, alternatives) in shortcut.keys.iter().enumerate() {
                    if index > 0 {
                        next("／");
                    }
                    keys.extend(alternatives.iter().map(|key| next(&key.to_string())));
                }
                assert_eq!(*left.get_or_insert(keys[0].x), keys[0].x);
                for key in &keys {
                    assert!(key.x >= name.x + name.width, "{key:?} {name:?}");
                    assert!(key.x + key.width <= dialog.x + dialog.width, "{key:?}");
                    assert!(key.height < 20.0, "按鍵換行了：{key:?}");
                }
                bottom = keys[keys.len() - 1].y + keys[keys.len() - 1].height;
                centers.push((keys[0].center_y(), keys[keys.len() - 1].center_y()));
            }
            for rows in centers.windows(2) {
                assert!(rows[1].0 - rows[0].1 >= 38.0, "列距太小：{rows:?}");
            }
        }
    }
}
