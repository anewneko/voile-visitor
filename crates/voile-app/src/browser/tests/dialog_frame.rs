use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use iced::{Color, Size};
use voile_core::delete::RecycleError;

use super::button_snapshots::{Shot, draw, paint};
use super::harness::{Files, Harness, set_aside};
use super::search::{index, type_address, with_libraries};
use crate::browser::Message;
use crate::browser::batch::BatchMessage;
use crate::browser::bookmarks::{BookmarkMessage, Pane};
use crate::browser::library::LibraryMessage;
use crate::browser::organize::{OrganizeMessage, Start};
use crate::browser::outline::OutlineMessage;
use crate::browser::search::SearchMessage;
use crate::browser::settings::{Section, SettingsMessage};
use crate::browser::tab::TabId;
use crate::theme;

const WINDOW: Size = Size::new(1000.0, 560.0);
const MARGIN: usize = 32;
const CORNER: usize = 15;

fn garden(files: &Files) -> Harness {
    let mut text = "# 筆記\n\n".to_owned();
    for index in 0..30 {
        let path = format!("筆記/記錄{index:02}.md");
        files.write(
            &path,
            &format!("# 記錄 {index}\n\n今天澆水，**番茄**長高了。\n"),
        );
        write!(text, "## 第 {index} 節\n\n內文\n\n").unwrap();
    }
    files.write("筆記/長文.md", &text);
    for index in 0..8 {
        files.write(&format!("書庫{index}/a.md"), "# 甲\n");
    }
    let roots: Vec<String> = (0..8).map(|index| format!("書庫{index}")).collect();
    let mut roots: Vec<&str> = roots.iter().map(String::as_str).collect();
    roots.insert(0, "筆記");
    let opened: Vec<PathBuf> = (0..30)
        .map(|index| files.path(&format!("筆記/記錄{index:02}.md")))
        .collect();
    let mut harness = with_libraries(files, &opened, &roots);
    let tabs: Vec<TabId> = harness.browser.tabs.iter().map(|tab| tab.id).collect();
    for id in tabs {
        harness.send(Message::TabPressed(id));
        harness.send(Message::DragEnded);
    }
    harness
}

fn scrolling_dialogs(
    harness: &mut Harness,
    files: &Files,
    mut each: impl FnMut(&mut Harness, &str),
) {
    type_address(harness, "澆水");
    each(harness, "search");
    harness.send(Message::Library(LibraryMessage::Open));
    each(harness, "library");
    harness.send(Message::Outline(OutlineMessage::Open(files.path("筆記"))));
    each(harness, "outline");
    harness.send(Message::Bookmarks(BookmarkMessage::Open(Pane::Visits)));
    each(harness, "visits");
    harness.send(Message::Settings(SettingsMessage::Open(Section::Keys)));
    each(harness, "settings");
    harness.send(Message::CloseDialog);
    harness.send(Message::Organize(OrganizeMessage::Start(Start::Merge)));
    each(harness, "merge");
    harness.send(Message::CloseDialog);
}

fn color_at(pixels: &[u8], width: u32, x: usize, y: usize) -> [u8; 3] {
    let at = (y * usize::try_from(width).unwrap() + x) * 4;
    pixels[at..at + 3].try_into().unwrap()
}

fn assert_whole_frame(harness: &Harness, name: &str, dark: bool) {
    let shot = Shot {
        dark,
        scale: 1.0,
        size: WINDOW,
        cursor: None,
        pressed: false,
        file: PathBuf::new(),
    };
    let (size, pixels) = paint(harness.browser.view(), &shot);
    let at = |x: usize, y: usize| color_at(&pixels, size.width, x, y);
    let scheme = theme::scheme(&theme::theme(dark));
    let Color { r, g, b, .. } = scheme.border;
    let border = [r, g, b].map(|part| {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "顏色分量介於 0 與 1 之間"
        )]
        let byte = (part * 255.0).round() as u8;
        byte
    });
    let same = |found: [u8; 3]| found.iter().zip(border).all(|(a, b)| a.abs_diff(b) <= 1);
    let left = if name == "library" { 140 } else { MARGIN };
    let right = usize::try_from(size.width).unwrap() - 1 - left;
    let bottom = usize::try_from(size.height).unwrap() - 1 - MARGIN;
    for y in MARGIN + CORNER..=bottom - CORNER {
        assert!(same(at(left, y)), "{name} 左邊框 y={y} {:?}", at(left, y));
        assert!(same(at(right, y)), "{name} 右邊框 y={y} {:?}", at(right, y));
    }
    for x in left + CORNER..=right - CORNER {
        assert!(same(at(x, MARGIN)), "{name} 上邊框 x={x}");
    }
    for x in left + 5..=right - 5 {
        assert!(
            same(at(x, bottom)),
            "{name} 下邊框 x={x} {:?}",
            at(x, bottom)
        );
    }
}

#[test]
fn scrolling_dialogs_keep_all_four_borders() {
    let files = Files::new();
    let mut harness = garden(&files);
    for dark in [false, true] {
        scrolling_dialogs(&mut harness, &files, |harness, name| {
            assert_whole_frame(harness, name, dark);
        });
    }
}

fn snap(harness: &mut Harness, dir: &Path, name: &str) {
    for (dark, theme) in [(false, "light"), (true, "dark")] {
        if harness.browser.dark != dark {
            harness.send(Message::ToggleTheme);
        }
        draw(
            harness.browser.view(),
            &Shot {
                dark,
                scale: 2.0,
                size: WINDOW,
                cursor: None,
                pressed: false,
                file: dir.join(format!("{name}-{theme}.png")),
            },
        );
    }
}

fn batch(harness: &mut Harness, message: BatchMessage) {
    harness.send(Message::Search(SearchMessage::Batch(message)));
}

fn merge(harness: &mut Harness, dir: &Path, name: &str) {
    type_address(harness, "合併用");
    for index in 0..3 {
        batch(harness, BatchMessage::Check(index, true));
    }
    batch(harness, BatchMessage::Merge);
    snap(harness, dir, &format!("{name}-choose"));
    harness.send(Message::Organize(OrganizeMessage::Plan));
    snap(harness, dir, &format!("{name}-confirm"));
    harness.send(Message::Organize(OrganizeMessage::Run));
    snap(harness, dir, &format!("{name}-result"));
    harness.send(Message::CloseDialog);
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app dialog_snapshots -- --ignored --nocapture"]
fn dialog_snapshots() {
    let dir = std::env::temp_dir().join("voile-wpba-snapshots");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let files = Files::new();
    let mut harness = garden(&files);
    scrolling_dialogs(&mut harness, &files, |harness, name| {
        snap(harness, &dir, &format!("frame-{name}"));
    });
    files.write(
        "筆記/摘要.md",
        "# 摘要\n\n| 工作 | 時間 |\n|------|:----:|\n| **施肥** | 早上 |\n\n## 帳號\n\n網站帳號 garden，密碼：>!hunter2!<\n",
    );
    files.write(
        "筆記/程式.md",
        "# 程式\n\n```c\nint **施肥 = &x; // ## 註解\n```\n\n- [ ] 見[說明](a.md)與*斜體*\n",
    );
    for name in ["甲", "乙", "丙"] {
        files.write(
            &format!("筆記/{name}.md"),
            &format!("# {name}\n\n合併用的內容\n"),
        );
    }
    index(&harness);
    for (query, name) in [
        ("施肥", "snippet"),
        ("garden", "snippet-private"),
        ("**施肥", "snippet-symbol"),
    ] {
        type_address(&mut harness, query);
        snap(&mut harness, &dir, name);
    }
    harness.browser.recycle = |path| {
        if path.ends_with("甲.md") || path.ends_with("乙.md") {
            Err(RecycleError::Unsupported)
        } else {
            set_aside(path)
        }
    };
    merge(&mut harness, &dir, "merge");
    harness.browser.recycle = set_aside;
    merge(&mut harness, &dir, "merge-done");
    eprintln!("截圖：{}", dir.display());
}
