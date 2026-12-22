use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::harness::{Files, Harness};
use crate::browser::Message;
use crate::browser::session::SessionMessage;
use crate::browser::zoom::ZoomMessage;

const SHOWCASE: &str = include_str!("../../../tests/fixtures/showcase.md");

fn repeated(times: usize) -> String {
    SHOWCASE.repeat(times)
}

fn average(rounds: u32, mut work: impl FnMut()) -> Duration {
    let start = Instant::now();
    for _ in 0..rounds {
        work();
    }
    start.elapsed() / rounds
}

#[test]
#[ignore = "量測效能：cargo test --release -p voile-app perf -- --ignored --nocapture"]
fn perf_rebuilding_the_view_on_every_wheel_tick() {
    for times in [1, 10, 100] {
        let files = Files::new();
        let path = files.write("long.md", &repeated(times));
        let mut harness = Harness::new(std::slice::from_ref(&path));
        harness.rebuild();
        let lines = harness.loaded().document.source().lines().count();
        let rebuild = average(20, || harness.rebuild());
        let wheel = average(20, || {
            harness.send(Message::Session(SessionMessage::Activity));
            harness.rebuild();
        });
        println!("{lines} 行：重建畫面 {rebuild:?}，滾輪一格（訊息＋重建）{wheel:?}");
    }
}

#[test]
#[ignore = "量測效能：cargo test --release -p voile-app perf -- --ignored --nocapture"]
fn perf_starting_with_many_tabs() {
    for (tabs, times) in [(1, 3), (10, 3), (30, 3), (10, 30)] {
        let files = Files::new();
        let paths: Vec<PathBuf> = (0..tabs)
            .map(|index| files.write(&format!("doc-{index}.md"), &repeated(times)))
            .collect();
        let start = Instant::now();
        let mut harness = Harness::new(&paths);
        harness.rebuild();
        println!(
            "{tabs} 個分頁、每份約 {} 行：啟動到第一次畫面 {:?}",
            SHOWCASE.lines().count() * times,
            start.elapsed()
        );
    }
}

#[test]
#[ignore = "量測效能：cargo test --release -p voile-app perf -- --ignored --nocapture"]
fn perf_zooming_a_long_document() {
    for times in [10, 100] {
        let files = Files::new();
        let path = files.write("long.md", &repeated(times));
        let mut harness = Harness::new(std::slice::from_ref(&path));
        harness.rebuild();
        let lines = harness.loaded().document.source().lines().count();
        let mut larger = true;
        let step = average(10, || {
            let message = if larger {
                ZoomMessage::Larger
            } else {
                ZoomMessage::Smaller
            };
            larger = !larger;
            harness.send(Message::Zoom(message));
            harness.rebuild();
        });
        harness.send(Message::Zoom(ZoomMessage::Larger));
        harness.send(Message::Zoom(ZoomMessage::Larger));
        let rebuild = average(10, || harness.rebuild());
        println!("{lines} 行：縮放一步（量測＋捲回原處＋重建）{step:?}，120% 重建畫面 {rebuild:?}");
    }
}
