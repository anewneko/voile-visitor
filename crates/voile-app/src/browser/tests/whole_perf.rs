use std::fmt::Write;
use std::time::{Duration, Instant};

use iced::advanced::clipboard;
use iced::advanced::renderer::{Headless, Style};
use iced::widget::text_editor::{Action, Edit};
use iced::{Event, Pixels, Renderer, Size, mouse, window};
use iced_test::futures::futures::executor::block_on;
use iced_test::runtime::user_interface::{Cache, UserInterface};
use voile_core::document::{Document, SourceRange};

use super::harness::{Files, Harness};
use crate::browser::Message;
use crate::editor::{self, Whole, WholeFace};
use crate::render::DEFAULT_FONT;
use crate::theme;

const WINDOW: Size = Size::new(1280.0, 900.0);
const PARTS: usize = 7;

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
    size: Size,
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
            size: WINDOW,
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
            timed(|| UserInterface::build(view, self.size, cache, &mut self.renderer));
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

    fn message(&mut self, message: editor::Message) -> Duration {
        let (task, spent) = timed(|| self.harness.browser.update(Message::Editor(message)));
        drop(task);
        spent
    }

    fn key(&mut self, edit: Edit) -> [Duration; PARTS] {
        let update = self.message(editor::Message::Action(Action::Edit(edit)));
        let [view, layout, draw, paint] = self.frame();
        [
            update,
            view,
            layout,
            draw,
            update + view + layout + draw,
            paint,
            update + view + layout + draw + paint,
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
                listed.contains("rustc.exe")
                    || listed.contains("cargo.exe")
                    || listed.matches("vwv-").count() > 1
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
    let [update, view, layout, draw, sum, paint, _] = samples.map(|mut part| median(&mut part));
    let enter = bench.key(Edit::Enter)[4];
    println!(
        "{label}｜更新 {update:.1?}｜畫面 {view:.1?}｜排版 {layout:.1?}｜繪製指令 {draw:.1?}｜CPU 合計 {sum:.1?}（最慢 {worst:.1?}）｜GPU 與讀回 {paint:.1?}｜Enter {enter:.1?}"
    );
}

fn at(source: &str, part: usize) -> usize {
    let target = source.len() * part / 2;
    source
        .match_indices("段，提醒")
        .map(|(index, _)| index)
        .min_by_key(|index| index.abs_diff(target))
        .expect("有引言")
}

fn run(lines: usize, whole: Whole, label: &str, rounds: usize) {
    wait_for_quiet();
    let source = document(lines);
    let mut bench = Bench::new(&source);
    let page: Duration = bench.frame().iter().sum();
    let count = source.lines().count();
    println!("{count} 行｜渲染畫面的第一個畫面 {page:.1?}");
    for (part, name) in ["開頭", "中間", "結尾"].iter().enumerate() {
        let place = at(bench.harness.loaded().document.source(), part);
        if whole.inner_scroll {
            bench.message(editor::Message::OpenWhole(Whole {
                primed: true,
                ..whole
            }));
            bench.frame();
        }
        let open = bench.message(editor::Message::OpenWhole(Whole { at: place, ..whole }));
        let first: Duration = bench.frame().iter().sum();
        println!("{count} 行｜{label}｜{name}｜進入：建立 {open:.1?}、第一個畫面 {first:.1?}");
        typing(&mut bench, &format!("{count} 行｜{label}｜{name}"), rounds);
    }
}

#[test]
#[ignore = "量測打字延遲：cargo test --release -p voile-app whole_perf -- --ignored --nocapture"]
fn whole_perf_typing() {
    let current = Whole::default();
    let deferred = Whole {
        deferred: true,
        ..current
    };
    let mixed = Whole {
        chunked: true,
        face: WholeFace::Mixed,
        ..deferred
    };
    println!("繪圖後端：{}", Bench::new("# 空\n").renderer.name());
    for lines in [1_000, 5_000, 20_000] {
        let rounds = if lines > 10_000 { 15 } else { 30 };
        run(lines, current, "照現有寫法", rounds);
        run(lines, mixed, "整頁排版、延後同步", rounds);
        let inner = Whole {
            inner_scroll: true,
            ..mixed
        };
        run(lines, inner, "只排看得到的、延後同步", rounds);
    }
}

#[test]
#[ignore = "量測改寬度：cargo test --release -p voile-app whole_resize -- --ignored --nocapture"]
fn whole_resize() {
    for lines in [1_000, 5_000, 20_000] {
        wait_for_quiet();
        let source = document(lines);
        let mut bench = Bench::new(&source);
        bench.message(editor::Message::OpenWhole(Whole {
            deferred: true,
            chunked: true,
            face: WholeFace::Mixed,
            ..Whole::default()
        }));
        bench.frame();
        bench.frame();
        let still: Duration = bench.frame().iter().take(3).sum();
        let mut samples = Vec::new();
        for width in [900.0, 820.0, 760.0, 700.0] {
            bench.size.width = width;
            samples.push(bench.frame().iter().take(3).sum());
        }
        println!(
            "{lines} 行｜捲動或閒置的一個畫面 {still:.1?}｜改寬度後重新折行 {:.1?}",
            median(&mut samples)
        );
    }
}

#[test]
#[ignore = "量測進入時間：cargo test --release -p voile-app whole_entry -- --ignored --nocapture"]
fn whole_entry() {
    for lines in [1_000, 5_000, 20_000] {
        for chunked in [false, true] {
            for face in [WholeFace::Mono, WholeFace::Mixed] {
                for inner_scroll in [false, true] {
                    if inner_scroll && !chunked {
                        continue;
                    }
                    wait_for_quiet();
                    let source = document(lines);
                    let mut bench = Bench::new(&source);
                    bench.frame();
                    let whole = Whole {
                        deferred: true,
                        inner_scroll,
                        chunked,
                        face,
                        at: 0,
                        primed: false,
                    };
                    let open = bench.message(editor::Message::OpenWhole(whole));
                    let [_, layout, draw, paint] = bench.frame();
                    println!(
                        "{lines} 行｜分段貼入 {chunked}｜{face:?}｜框內捲動 {inner_scroll}｜建立 {open:.1?}｜排版 {layout:.1?}｜繪製指令 {draw:.1?}｜GPU {paint:.1?}"
                    );
                }
            }
        }
    }
}

#[test]
#[ignore = "量測各步驟：cargo test --release -p voile-app whole_steps -- --ignored --nocapture"]
fn whole_steps() {
    wait_for_quiet();
    for lines in [1_000, 5_000, 20_000] {
        let source = document(lines);
        let middle = at(&source, 1);
        let mut document = Document::new(&source);
        let mut page = crate::render::Page::new(&document, &theme::theme(false));
        let content = iced::widget::text_editor::Content::<Renderer>::with_text(&source);
        let mut plain = source.clone();
        let mut steps: [Vec<Duration>; 6] = Default::default();
        for _ in 0..15 {
            steps[0].push(timed(|| content.text()).1);
            steps[1].push(
                timed(|| {
                    document
                        .replace_range(SourceRange::new(middle, middle), "字")
                        .expect("字元邊界");
                })
                .1,
            );
            steps[2].push(timed(|| page.sync(&document)).1);
            steps[3].push(timed(|| document.source() != source).1);
            steps[4].push(timed(|| plain.insert(middle, '字')).1);
            steps[5].push(timed(|| content.lines().map(|line| line.text.len()).sum::<usize>()).1);
        }
        let [text, parse, sync, compare, insert, walk] = steps.map(|mut step| median(&mut step));
        println!(
            "{} 行、{} 位元組、{} 個區塊｜取出全文 {text:.1?}｜重新解析 {parse:.1?}｜渲染頁同步 {sync:.1?}｜和存檔比對 {compare:.1?}｜只改字串 {insert:.1?}｜走訪各行 {walk:.1?}",
            source.lines().count(),
            source.len(),
            document.blocks().len()
        );
    }
}
