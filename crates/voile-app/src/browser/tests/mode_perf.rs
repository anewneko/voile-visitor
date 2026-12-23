use std::fmt::Write;
use std::time::{Duration, Instant};

use iced::advanced::clipboard;
use iced::advanced::renderer::{Headless, Style};
use iced::widget::text_editor::{Action, Edit};
use iced::{Event, Pixels, Renderer, Size, Task, mouse, window};
use iced_test::futures::futures::StreamExt;
use iced_test::futures::futures::executor::block_on;
use iced_test::runtime::task::into_stream;
use iced_test::runtime::user_interface::{Cache, UserInterface};

use super::harness::{Files, Harness};
use crate::browser::Message;
use crate::browser::mode::Mode;
use crate::editor;
use crate::render::DEFAULT_FONT;
use crate::theme;

const WINDOW: Size = Size::new(1280.0, 900.0);
const PARTS: usize = 6;

fn document(lines: usize) -> String {
    let mut text = String::from("---\ntags: [設計, rust]\n---\n");
    let mut section = 0;
    while text.lines().count() < lines {
        for _ in 0..(lines / 400).max(1) {
            section += 1;
            write!(
                text,
                "## 第 {section} 節：索引 Index {section}\n\n\
                 全文索引用 **SQLite FTS5** 與 trigram 分詞，第 {section} 次比較之後決定不另外引入搜尋引擎。查詢時先取候選，再回到原文確認是否真的包含，排序與片段都在 core 計算，詳見[工作日誌](日誌-{section}.md)。\n\n\
                 This paragraph mixes *English words* 和中文，number {section}，`inline code` 也會出現在句子中間，長度足以在 760 px 的欄寬裡折成兩行以上。\n\n\
                 - 清單項目 {section}，含 **粗體** 與[連結](a.md)\n- [ ] 待辦：補上第 {section} 節的測試\n- [x] 已完成的項目\n\n\
                 | 欄位 | 說明 {section} |\n|------|------|\n| path | 相對於書庫根目錄的路徑 |\n| hash | 內容雜湊 |\n\n\
                 ```rust\nlet index = Index::open(&file, {section})?;\nindex.update(\"中文\")?;\n```\n\n\
                 > 引言第 {section} 段，提醒之後的人不要忘記更新索引。\n\n"
            )
            .expect("可寫入字串");
        }
    }
    text
}

struct Bench {
    harness: Harness,
    renderer: Renderer,
    cache: Cache,
}

fn timed<T>(work: impl FnOnce() -> T) -> (T, Duration) {
    let started = Instant::now();
    let value = work();
    (value, started.elapsed())
}

impl Bench {
    fn new(source: &str) -> Self {
        let files = Files::new();
        let path = files.write("long.md", source);
        let harness = Harness::new(std::slice::from_ref(&path));
        let renderer = block_on(<Renderer as Headless>::new(
            DEFAULT_FONT,
            Pixels(16.0),
            None,
        ))
        .expect("繪圖器");
        Self {
            harness,
            renderer,
            cache: Cache::new(),
        }
    }

    fn frame(&mut self) -> [Duration; 4] {
        let theme = self.harness.view_theme();
        let scheme = theme::scheme(&theme);
        let (view, viewed) = timed(|| self.harness.browser.view());
        let cache = std::mem::take(&mut self.cache);
        let (mut ui, layout) =
            timed(|| UserInterface::build(view, WINDOW, cache, &mut self.renderer));
        let redraw = Event::Window(window::Event::RedrawRequested(Instant::now()));
        let ((), draw) = timed(|| {
            let _ = ui.update(
                &[redraw],
                mouse::Cursor::Unavailable,
                &mut self.renderer,
                &mut clipboard::Null,
                &mut Vec::new(),
            );
            let style = Style {
                text_color: scheme.text,
            };
            ui.draw(
                &mut self.renderer,
                &theme,
                &style,
                mouse::Cursor::Unavailable,
            );
        });
        self.cache = ui.into_cache();
        let (_, paint) = timed(|| {
            self.renderer
                .screenshot(Size::new(1280, 900), 1.0, scheme.window)
        });
        [viewed, layout, draw, paint]
    }

    fn operate(&mut self, task: Task<Message>) -> Duration {
        let mut spent = Duration::ZERO;
        let Some(mut stream) = into_stream(task) else {
            return spent;
        };
        while let Some(action) = block_on(stream.next()) {
            let iced_test::runtime::Action::Widget(mut operation) = action else {
                continue;
            };
            let cache = std::mem::take(&mut self.cache);
            let view = self.harness.browser.view();
            let mut ui = UserInterface::build(view, WINDOW, cache, &mut self.renderer);
            spent += timed(|| {
                ui.operate(&self.renderer, operation.as_mut());
                let _ = operation.finish();
            })
            .1;
            self.cache = ui.into_cache();
        }
        spent
    }

    fn switch(&mut self, mode: Mode) -> [Duration; 2] {
        let id = self.harness.active().id;
        let (task, build) = timed(|| self.harness.browser.apply_mode(id, mode, None));
        let first = self.frame().iter().sum();
        self.operate(task);
        self.frame();
        [build, first]
    }

    fn key(&mut self, edit: Edit) -> [Duration; PARTS] {
        let message = Message::Editor(editor::Message::Action(Action::Edit(edit)));
        let (task, update) = timed(|| self.harness.browser.update(message));
        let [view, layout, draw, paint] = self.frame();
        let follow = self.operate(task);
        let layout = view + layout;
        [
            update,
            layout,
            draw,
            follow,
            update + layout + draw + follow,
            paint,
        ]
    }
}

fn wait_for_quiet() {
    let busy = || {
        std::process::Command::new("tasklist")
            .args(["/NH"])
            .output()
            .is_ok_and(|output| {
                let listed = String::from_utf8_lossy(&output.stdout).into_owned();
                listed.contains("rustc.exe") || listed.matches("vwv-").count() > 1
            })
    };
    let started = Instant::now();
    while busy() && started.elapsed() < Duration::from_secs(120) {
        std::thread::sleep(Duration::from_secs(2));
    }
    if busy() {
        println!("（有其他編譯在跑，數字可能偏高）");
    }
}

fn median(samples: &mut [Duration]) -> Duration {
    samples.sort_unstable();
    samples[samples.len() / 2]
}

fn typing(bench: &mut Bench, label: &str, rounds: usize) {
    let mut samples: [Vec<Duration>; PARTS] = Default::default();
    for round in 0..rounds + 3 {
        let parts = bench.key(Edit::Insert(if round % 2 == 0 { '字' } else { 'a' }));
        if round >= 3 {
            for (samples, part) in samples.iter_mut().zip(parts) {
                samples.push(part);
            }
        }
    }
    let worst = samples[4].iter().max().copied().unwrap_or_default();
    let [update, layout, draw, follow, sum, paint] = samples.map(|mut part| median(&mut part));
    println!(
        "{label}｜更新 {update:.1?}｜排版 {layout:.1?}｜繪製指令 {draw:.1?}｜捲動跟著游標 {follow:.1?}｜CPU 合計 {sum:.1?}（最慢 {worst:.1?}）｜GPU 與讀回 {paint:.1?}"
    );
}

fn measure(lines: usize, rounds: usize) {
    wait_for_quiet();
    let source = document(lines);
    let count = source.lines().count();
    let mut bench = Bench::new(&source);
    let page: Duration = bench.frame().iter().sum();
    println!("{count} 行｜渲染畫面的第一個畫面 {page:.1?}");
    let blocks = bench.harness.loaded().document.blocks().len();
    for (part, name) in ["開頭", "中間", "結尾"].iter().enumerate() {
        let [build, first] = bench.switch(Mode::Source);
        println!("{count} 行｜{name}｜切到原始文字：建立 {build:.1?}、第一個畫面 {first:.1?}");
        let tab = bench.harness.browser.active_tab_mut().expect("有分頁");
        tab.arrive_at_block((blocks - 1) * part / 2);
        typing(&mut bench, &format!("{count} 行｜{name}"), rounds);
        let [build, first] = bench.switch(Mode::Locked);
        println!("{count} 行｜{name}｜切回渲染畫面：{build:.1?}、第一個畫面 {first:.1?}");
    }
}

#[test]
#[ignore = "量測原始文字：cargo test --release -p voile-app mode_perf_short -- --ignored --nocapture"]
fn mode_perf_short() {
    measure(1_000, 30);
}

#[test]
#[ignore = "量測原始文字：cargo test --release -p voile-app mode_perf_medium -- --ignored --nocapture"]
fn mode_perf_medium() {
    measure(5_000, 30);
}

#[test]
#[ignore = "量測原始文字：cargo test --release -p voile-app mode_perf_long -- --ignored --nocapture"]
fn mode_perf_long() {
    measure(20_000, 15);
}
