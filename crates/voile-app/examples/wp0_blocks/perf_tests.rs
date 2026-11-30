use std::path::PathBuf;
use std::time::{Duration, Instant};

use iced::widget::text_editor::{Action, Edit};
use iced_test::core::{Event, mouse};

use crate::harness::{Frame, Harness};
use crate::{App, Message, sample};

const ROUNDS: u32 = 20;

fn average(frames: &[Frame]) -> (Duration, Duration) {
    let count = u32::try_from(frames.len()).expect("回合數很小");
    let layout = frames.iter().map(|frame| frame.layout).sum::<Duration>() / count;
    let draw = frames.iter().map(|frame| frame.draw).sum::<Duration>() / count;
    (layout, draw)
}

#[test]
#[ignore = "效能量測：cargo test --release --example wp0_blocks -- --ignored --nocapture"]
fn measure_large_document_costs() {
    for lines in [5_000, 20_000] {
        let source = sample::generate(lines);
        let started = Instant::now();
        let mut app = App::with_document(PathBuf::from("big.md"), source.clone(), source);
        let parse = started.elapsed();
        let mut harness = Harness::new();

        let first = harness.frame(&app, &[]);
        let warm: Vec<Frame> = (0..ROUNDS).map(|_| harness.frame(&app, &[])).collect();

        let wheel = Event::Mouse(mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Lines { x: 0.0, y: -3.0 },
        });
        let scroll: Vec<Frame> = (0..ROUNDS)
            .map(|_| harness.frame(&app, std::slice::from_ref(&wheel)))
            .collect();

        let _ = app.update(Message::Edit(app.blocks.len() / 2));
        let _ = harness.frame(&app, &[]);
        let typing: Vec<Frame> = (0..ROUNDS)
            .map(|_| {
                let _ = app.update(Message::EditorAction(Action::Edit(Edit::Insert('字'))));
                harness.frame(&app, &[])
            })
            .collect();

        let started = Instant::now();
        let _ = app.update(Message::Commit);
        let commit = started.elapsed();
        let after_commit = harness.frame(&app, &[]);

        let started = Instant::now();
        let _ = app.update(Message::ToggleRaw);
        let raw_open = started.elapsed();
        let _ = harness.frame(&app, &[]);
        let raw_typing: Vec<Frame> = (0..ROUNDS)
            .map(|_| {
                let _ = app.update(Message::RawAction(Action::Edit(Edit::Insert('字'))));
                harness.frame(&app, &[])
            })
            .collect();

        eprintln!("== {lines} 行／{} 區塊 ==", app.blocks.len());
        eprintln!("切分＋解析：{parse:?}");
        eprintln!("首次（layout／draw）：{:?}", (first.layout, first.draw));
        eprintln!("有快取的重繪（layout／draw）：{:?}", average(&warm));
        eprintln!("滾輪捲動每次（layout／draw）：{:?}", average(&scroll));
        eprintln!("區塊編輯中每鍵（layout／draw）：{:?}", average(&typing));
        eprintln!(
            "完成編輯：重新切分 {commit:?}、下一幀 layout {:?}",
            after_commit.layout
        );
        eprintln!(
            "全文原始碼模式：開啟 {raw_open:?}、每鍵（layout／draw）{:?}",
            average(&raw_typing)
        );
    }
}

#[test]
#[ignore = "截圖：cargo test --example wp0_blocks -- --ignored --nocapture"]
fn report_snapshots() {
    use iced::widget::Id;
    use iced_test::simulator::Simulator;

    let dir = std::env::temp_dir().join("voile-wp0-snapshots");
    let settings = || iced::Settings {
        default_font: crate::DEFAULT_FONT,
        ..iced::Settings::default()
    };
    let mut app = App::with_document(
        PathBuf::from("index.md"),
        sample::INDEX.to_owned(),
        sample::INDEX.to_owned(),
    );
    let mut ui = Simulator::with_size(settings(), crate::harness::WINDOW, app.view());
    let snapshot = ui.snapshot(&iced::Theme::Light).expect("可截圖");
    let _ = std::fs::remove_file(dir.join("blocks-render-wgpu.png"));
    assert!(
        snapshot
            .matches_image(dir.join("blocks-render.png"))
            .expect("可寫入")
    );
    drop(ui);

    let _ = app.update(Message::Edit(1));
    let mut ui = Simulator::with_size(settings(), crate::harness::WINDOW, app.view());
    ui.click(Id::from(crate::EDITOR_ID)).expect("可聚焦");
    let snapshot = ui.snapshot(&iced::Theme::Light).expect("可截圖");
    let _ = std::fs::remove_file(dir.join("blocks-edit-wgpu.png"));
    assert!(
        snapshot
            .matches_image(dir.join("blocks-edit.png"))
            .expect("可寫入")
    );
    eprintln!("截圖：{}", dir.display());
}
