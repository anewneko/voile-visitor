use std::fs;

use iced::keyboard::key::Named;
use iced::{Event, Point, mouse};
use iced_test::simulator::Simulator;

use super::harness::{Files, Harness};
use super::menu_keys::press;
use super::search::{settings, with_libraries};
use super::split::split;
use crate::browser::Message;
use crate::browser::settings::{Section, SettingsMessage};
use crate::browser::split::SplitMessage;
use crate::browser::tab_menu::TabMenuMessage;
use crate::render::{self, PieceKey, Selection, Spot};

const SIZE: (f32, f32) = (1000.0, 700.0);
const SOURCE: &str = "# 書庫設計\n\n全文索引用 **SQLite FTS5**，一份文件一列。\n\n\
     第二段文字，選取到這裡為止，後面還有一些字。\n\n- 比較兩種分詞\n- 寫測試\n";

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app menu_snapshots -- --ignored --nocapture"]
fn menu_snapshots() {
    let dir = std::env::temp_dir().join("voile-wpab-snapshots");
    let _ = fs::remove_dir_all(&dir);
    let snap = |harness: &mut Harness, name: &str, hovered: Option<&str>| {
        for dark in [false, true] {
            if harness.browser.dark != dark {
                harness.send(Message::ToggleTheme);
            }
            let mut ui = Simulator::with_size(settings(), SIZE, harness.browser.view());
            if let Some(label) = hovered {
                let at = ui.find(label).expect("找得到項目").bounds().center();
                ui.point_at(at);
                let _ = ui.simulate([Event::Mouse(mouse::Event::CursorMoved { position: at })]);
            }
            let snapshot = ui.snapshot(&harness.browser.theme()).expect("可截圖");
            let theme = if dark { "dark" } else { "light" };
            let file = dir.join(format!("{name}-{theme}.png"));
            assert!(snapshot.matches_image(file).expect("可寫入"));
        }
    };
    let files = Files::new();
    let path = files.write("筆記/書庫設計.md", SOURCE);
    let other = files.write("筆記/日誌.md", "# 日誌\n\n今天的事。\n");
    let mut harness = with_libraries(&files, &[path, other], &["筆記"]);

    press(&mut harness, Named::F10);
    snap(&mut harness, "more-opened", None);
    press(&mut harness, Named::ArrowDown);
    snap(&mut harness, "more-mouse-elsewhere", Some("書籤"));
    press(&mut harness, Named::Escape);

    press(&mut harness, Named::ContextMenu);
    snap(&mut harness, "page-corner", None);
    press(&mut harness, Named::Escape);

    let spot = |block, offset| Spot {
        key: PieceKey { block, piece: 0 },
        offset,
    };
    harness.send(Message::Page(render::Message::Select(Some(Selection {
        anchor: spot(1, 6),
        focus: spot(2, "第二段文字，選取到這裡".len()),
    }))));
    press(&mut harness, Named::ContextMenu);
    snap(&mut harness, "page-selection", None);
    press(&mut harness, Named::Escape);

    harness.type_at_start(2, "正在編輯");
    let _ = harness.input_method_cursor();
    press(&mut harness, Named::ContextMenu);
    snap(&mut harness, "page-editing", None);
    press(&mut harness, Named::Escape);
    press(&mut harness, Named::Escape);

    let id = harness.active().id;
    harness.send(Message::TabMenu(TabMenuMessage::Pointed(Point::new(
        260.0, 24.0,
    ))));
    harness.send(Message::TabMenu(TabMenuMessage::Open(id)));
    snap(&mut harness, "tab-by-mouse", None);
    press(&mut harness, Named::ArrowUp);
    snap(&mut harness, "tab-up", None);
    press(&mut harness, Named::Escape);

    harness.send(split(SplitMessage::Toggle));
    press(&mut harness, Named::ContextMenu);
    snap(&mut harness, "split-focused-half", None);
    press(&mut harness, Named::Escape);
    harness.send(Message::Settings(SettingsMessage::Open(Section::Keys)));
    snap(&mut harness, "keys", None);
    eprintln!("截圖：{}", dir.display());
}
