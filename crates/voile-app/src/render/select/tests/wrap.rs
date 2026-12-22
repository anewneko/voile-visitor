use iced::{Event, Point, Rectangle, mouse};
use iced_test::selector::Candidate;
use iced_test::simulator::Simulator;

use super::{block_bounds, page, settings};
use crate::render::Page;
use crate::render::select::PieceKey;
use crate::render::select::piece::PieceState;

const LONG_WORD: &str = "https://example.com/a-very-long-address-without-any-break-at-all-0123456789abcdefghijklmnopqrstuvwxyz-0123456789abcdefghijklmnopqrstuvwxyz";

fn table_source() -> String {
    let long = "這一格的文字很長，需要在格子裡自動換行才放得下，".repeat(4);
    format!(
        "| 編號 | 說明 | 備註 |\n|--:|---|---|\n| 1 | {long} | {LONG_WORD} |\n| 22 | 短 | {long} |\n"
    )
}

fn code_source() -> String {
    let line = format!("let value = \"{}\";", "abcdefghij ".repeat(16));
    format!("```text\nfn main() {{\n    {line}\n}}\n```\n")
}

#[derive(Debug, Clone, Copy)]
struct Shown {
    key: PieceKey,
    bounds: Rectangle,
    widest: f32,
    lines: usize,
}

fn pieces(page: &Page, width: f32) -> Vec<Shown> {
    let mut ui = Simulator::with_size(settings(), (width, 800.0), page.view());
    let mut found = Vec::new();
    let _ = ui.find(|candidate: Candidate<'_>| {
        if let Candidate::Custom { bounds, state, .. } = candidate
            && let Some(piece) = state.downcast_ref::<PieceState>()
        {
            let runs: Vec<f32> = piece
                .paragraph
                .buffer()
                .layout_runs()
                .map(|run| run.line_w)
                .collect();
            found.push(Shown {
                key: piece.key,
                bounds,
                widest: runs.iter().copied().fold(0.0, f32::max),
                lines: runs.len(),
            });
        }
        None::<()>
    });
    found
}

fn piece(found: &[Shown], index: usize) -> Shown {
    *found
        .iter()
        .find(|shown| shown.key.piece == index)
        .unwrap_or_else(|| panic!("找不到第 {index} 個片段：{found:?}"))
}

fn assert_inside(found: &[Shown], column: Rectangle) {
    for shown in found {
        let right = shown.bounds.x + shown.widest;
        assert!(
            right <= column.x + column.width + 0.5,
            "片段超出欄寬：{shown:?}，欄 {column:?}"
        );
        assert!(shown.widest <= shown.bounds.width + 0.5, "{shown:?}");
    }
}

#[test]
fn a_wide_table_fits_the_column_and_keeps_short_columns_on_one_line() {
    let page = page(&table_source());
    let column = block_bounds(&page, 0);
    let found = pieces(&page, 1000.0);
    assert_inside(&found, column);
    assert_eq!(piece(&found, 3).lines, 1, "編號欄不應換行：{found:?}");
    assert_eq!(piece(&found, 6).lines, 1, "編號欄不應換行：{found:?}");
    assert!(piece(&found, 4).lines > 1, "長格子應換行：{found:?}");
    assert!(piece(&found, 5).lines > 1, "長網址應斷開：{found:?}");
}

#[test]
fn a_narrow_table_keeps_its_natural_width() {
    let page = page("| 甲 | 乙 |\n|---|---|\n| 1 | 2 |\n");
    let column = block_bounds(&page, 0);
    let found = pieces(&page, 1000.0);
    let right = found
        .iter()
        .map(|shown| shown.bounds.x + shown.bounds.width)
        .fold(0.0, f32::max);
    assert!(right < column.x + column.width / 2.0, "{found:?}");
    assert!(found.iter().all(|shown| shown.lines == 1));
}

#[test]
fn long_code_lines_and_unbroken_words_wrap_inside_the_column() {
    let source = format!(
        "{}\n段落裡的長網址 {LONG_WORD} 與 `{LONG_WORD}`\n",
        code_source()
    );
    let page = page(&source);
    for index in 0..2 {
        let column = block_bounds(&page, index);
        let found: Vec<Shown> = pieces(&page, 1000.0)
            .into_iter()
            .filter(|shown| shown.key.block == index)
            .collect();
        assert_inside(&found, column);
    }
    let code = piece(&pieces(&page, 1000.0), 0);
    assert!(code.lines > 3, "程式碼長行應換行：{code:?}");
}

#[test]
fn resizing_the_window_reflows_tables_and_code() {
    let source = format!("{}\n{}", table_source(), code_source());
    let page = page(&source);
    let wide = pieces(&page, 1000.0);
    let narrow = pieces(&page, 600.0);
    for (block, index) in [(0, 4), (1, 0)] {
        let pick = |found: &[Shown]| {
            found
                .iter()
                .find(|shown| {
                    shown.key
                        == PieceKey {
                            block,
                            piece: index,
                        }
                })
                .map(|shown| shown.lines)
                .expect("找得到片段")
        };
        assert!(pick(&narrow) > pick(&wide), "{block}/{index}");
    }
}

fn drag(page: &mut Page, from: Point, to: Point) -> Option<String> {
    let mut ui = Simulator::with_size(settings(), super::WINDOW, page.view());
    ui.point_at(from);
    let _ = ui.simulate([Event::Mouse(mouse::Event::ButtonPressed(
        mouse::Button::Left,
    ))]);
    ui.point_at(to);
    let _ = ui.simulate([Event::Mouse(mouse::Event::CursorMoved { position: to })]);
    let _ = ui.simulate([Event::Mouse(mouse::Event::ButtonReleased(
        mouse::Button::Left,
    ))]);
    let messages: Vec<_> = ui.into_messages().collect();
    let selection = messages
        .into_iter()
        .rev()
        .find_map(|message| match message {
            crate::render::Message::Select(selection) => selection,
            _ => None,
        });
    page.set_selection(selection);
    page.selected_text()
}

#[test]
fn copying_wrapped_code_and_table_rows_adds_no_line_breaks() {
    let code = code_source();
    let mut page = page(&code);
    let bounds = block_bounds(&page, 0);
    let text = drag(
        &mut page,
        Point::new(bounds.x + 17.0, bounds.y + 14.0),
        Point::new(
            bounds.x + bounds.width - 2.0,
            bounds.y + bounds.height - 2.0,
        ),
    );
    let expected = code
        .trim_start_matches("```text\n")
        .trim_end_matches("```\n")
        .trim_end();
    assert_eq!(text.as_deref().map(str::trim_end), Some(expected));

    let mut page = super::page(&table_source());
    let found = pieces(&page, super::WINDOW.0);
    let first = piece(&found, 0).bounds;
    let last = piece(&found, 8).bounds;
    let text = drag(
        &mut page,
        Point::new(first.x + 1.0, first.y + 8.0),
        Point::new(last.x + last.width - 1.0, last.y + last.height - 2.0),
    )
    .expect("拖曳後應有選取");
    assert_eq!(text.lines().count(), 3, "{text:?}");
    assert!(text.contains(&format!("\t{LONG_WORD}\n")), "{text:?}");
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app wrap_snapshots -- --ignored --nocapture"]
fn wrap_snapshots() {
    let dir = std::env::temp_dir().join("voile-wpn-snapshots");
    let _ = std::fs::remove_dir_all(&dir);
    let source = format!(
        "{}\n{}\n段落裡的長網址 {LONG_WORD} 與 `{LONG_WORD}`，{}[{}](./gone.md)\n",
        table_source(),
        code_source(),
        "斷鏈前面的文字".repeat(6),
        "這是一個已經斷掉而且很長的連結".repeat(3)
    );
    let selection = Some(crate::render::select::Selection {
        anchor: super::spot(0, 4, 30),
        focus: super::spot(1, 0, 60),
    });
    for (name, theme) in [
        ("light", crate::theme::theme(false)),
        ("dark", crate::theme::theme(true)),
    ] {
        for (width, selected) in [(1000.0, None), (1000.0, selection), (640.0, selection)] {
            let mut page = Page::new(&voile_core::document::Document::new(&source), &theme);
            page.set_selection(selected);
            page.set_marks(&["換行".to_owned()], None);
            page.set_broken(std::iter::once("./gone.md".to_owned()).collect());
            let mut ui = Simulator::with_size(settings(), (width, 900.0), page.view());
            let snapshot = ui.snapshot(&theme).expect("可截圖");
            let tag = if selected.is_some() {
                "selected"
            } else {
                "plain"
            };
            let file = dir.join(format!("wrap-{width}-{tag}-{name}.png"));
            assert!(snapshot.matches_image(file).expect("可寫入"));
        }
    }
    eprintln!("截圖：{}", dir.display());
}

#[test]
fn links_on_a_wrapped_line_of_a_table_cell_are_clickable() {
    let words = "很長的連結文字".repeat(12);
    let source = format!(
        "| 編號 | 說明 |\n|---|---|\n| 1 | {} [{words}](./target.md) |\n",
        "前面的文字".repeat(10)
    );
    let page = page(&source);
    let cell = piece(&pieces(&page, super::WINDOW.0), 3);
    assert!(cell.lines > 2, "{cell:?}");
    let mut ui = Simulator::with_size(settings(), super::WINDOW, page.view());
    ui.point_at(Point::new(
        cell.bounds.x + 5.0,
        cell.bounds.y + cell.bounds.height - 8.0,
    ));
    let _ = ui.simulate(iced_test::simulator::click());
    let messages: Vec<_> = ui.into_messages().collect();
    assert_eq!(
        messages,
        [crate::render::Message::LinkClicked(
            "./target.md".to_owned()
        )]
    );
}
