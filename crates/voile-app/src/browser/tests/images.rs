use std::fs;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::time::Duration;

use iced::Size;
use iced_test::simulator::Simulator;
use voile_core::library::Registry;

use super::harness::{Files, Harness, long_document};
use super::search::settings;
use super::split::{shown, split};
use crate::browser::Message;
use crate::browser::imaging::ImageMessage;
use crate::browser::library::Libraries;
use crate::browser::split::SplitMessage;
use crate::browser::tab::TabId;
use crate::images::{DiskCache, sample_png};
use crate::render::{self, Picture};

const UNREACHABLE: &str = "http://127.0.0.1:1/x.png";
const ALSO_UNREACHABLE: &str = "http://127.0.0.1:1/y.png";
const UPLOAD_WAIT: Duration = Duration::from_secs(2);

fn open(files: &Files, path: &Path) -> Harness {
    let mut harness = Harness::new(&[]);
    harness.browser.images.cache = Some(DiskCache::new(files.path("image-cache")));
    harness.send(Message::FilesChosen(vec![path.to_path_buf()]));
    harness
}

fn picture(harness: &Harness, src: &str) -> Option<Picture> {
    harness.loaded().page.picture(src).cloned()
}

fn size(harness: &Harness, src: &str) -> Option<Size> {
    match picture(harness, src) {
        Some(Picture::Ready { size, .. }) => Some(size),
        _ => None,
    }
}

fn write_png(files: &Files, relative: &str, width: u32, height: u32) -> PathBuf {
    let path = files.path(relative);
    fs::create_dir_all(path.parent().expect("有上層資料夾")).expect("可建立資料夾");
    fs::write(&path, sample_png(width, height)).expect("可寫入");
    path
}

fn failed(harness: &Harness, src: &str) -> bool {
    matches!(picture(harness, src), Some(Picture::Failed(_)))
}

#[test]
fn local_images_load_from_relative_encoded_and_library_root_paths() {
    let files = Files::new();
    write_png(&files, "books/notes/img/a b.png", 3, 2);
    write_png(&files, "books/notes/中文.png", 4, 2);
    write_png(&files, "books/assets/root.png", 5, 2);
    let doc = files.write(
        "books/notes/a.md",
        "![甲](img/a%20b.png) ![乙](<img/a b.png>) ![丙](中文.png) ![丁](/assets/root.png)\n",
    );
    let mut harness = Harness::new(&[]);
    let mut registry = Registry::load(&files.path("config")).unwrap();
    registry.add(&files.path("books")).unwrap();
    harness.browser.libraries = Libraries::new(registry);
    harness.send(Message::FilesChosen(vec![doc]));
    assert_eq!(size(&harness, "img/a%20b.png"), Some(Size::new(3.0, 2.0)));
    assert_eq!(size(&harness, "img/a b.png"), Some(Size::new(3.0, 2.0)));
    assert_eq!(size(&harness, "中文.png"), Some(Size::new(4.0, 2.0)));
    assert_eq!(
        size(&harness, "/assets/root.png"),
        Some(Size::new(5.0, 2.0))
    );
}

#[test]
fn missing_files_show_the_reason() {
    let files = Files::new();
    let doc = files.write("a.md", "![圖說](nope.png)\n");
    let harness = open(&files, &doc);
    assert!(matches!(
        picture(&harness, "nope.png"),
        Some(Picture::Failed(reason)) if reason == "找不到檔案"
    ));
}

#[test]
fn reload_and_external_changes_reread_local_images() {
    let files = Files::new();
    let image = write_png(&files, "a.png", 2, 2);
    let doc = files.write("a.md", "![](a.png)\n");
    let mut harness = open(&files, &doc);
    assert_eq!(size(&harness, "a.png"), Some(Size::new(2.0, 2.0)));
    write_png(&files, "a.png", 6, 3);
    harness.send(Message::Reload);
    assert_eq!(size(&harness, "a.png"), Some(Size::new(6.0, 3.0)));
    write_png(&files, "a.png", 8, 4);
    harness.send(Message::Images(ImageMessage::Changed(vec![image])));
    assert_eq!(size(&harness, "a.png"), Some(Size::new(8.0, 4.0)));
}

#[test]
fn web_images_wait_for_a_click_and_failures_show_a_reason() {
    let files = Files::new();
    let doc = files.write("a.md", &format!("![遠端]({UNREACHABLE})\n"));
    let mut harness = open(&files, &doc);
    assert_eq!(picture(&harness, UNREACHABLE), Some(Picture::Blocked));
    assert_eq!(harness.loaded().page.blocked_count(), 1);
    harness.send(Message::Page(render::Message::LoadImage(
        UNREACHABLE.to_owned(),
    )));
    assert!(failed(&harness, UNREACHABLE));
    assert_eq!(harness.loaded().page.blocked_count(), 0);
}

#[test]
fn loading_all_web_images_is_remembered_for_the_document() {
    let files = Files::new();
    let doc = files.write(
        "a.md",
        &format!("![甲]({UNREACHABLE})\n\n![乙]({ALSO_UNREACHABLE})\n"),
    );
    let other = files.write("b.md", &format!("![丙]({UNREACHABLE})\n"));
    let mut harness = open(&files, &doc);
    assert_eq!(harness.loaded().page.blocked_count(), 2);
    harness.send(Message::Images(ImageMessage::LoadAll));
    assert!(failed(&harness, UNREACHABLE));
    assert!(failed(&harness, ALSO_UNREACHABLE));
    harness.send(Message::Reload);
    assert!(failed(&harness, UNREACHABLE));
    assert!(failed(&harness, ALSO_UNREACHABLE));
    harness.send(Message::FilesChosen(vec![other]));
    assert!(failed(&harness, UNREACHABLE));
}

#[test]
fn cached_web_images_show_without_asking() {
    let files = Files::new();
    let cache = DiskCache::new(files.path("image-cache"));
    cache.write(UNREACHABLE, &sample_png(7, 3));
    let doc = files.write(
        "a.md",
        &format!("![甲]({UNREACHABLE})\n\n![乙]({ALSO_UNREACHABLE})\n"),
    );
    let harness = open(&files, &doc);
    assert_eq!(size(&harness, UNREACHABLE), Some(Size::new(7.0, 3.0)));
    assert_eq!(picture(&harness, ALSO_UNREACHABLE), Some(Picture::Blocked));
    assert_eq!(harness.loaded().page.blocked_count(), 1);
}

#[test]
fn the_load_bar_shows_only_while_web_images_wait() {
    let files = Files::new();
    let doc = files.write("a.md", &format!("![遠端]({UNREACHABLE})\n"));
    let plain = files.write("b.md", "沒有圖片\n");
    let mut harness = open(&files, &plain);
    assert!(harness.browser.image_bar().is_none());
    harness.send(Message::FilesChosen(vec![doc]));
    assert!(harness.browser.image_bar().is_some());
    harness.send(Message::Images(ImageMessage::LoadAll));
    assert!(harness.browser.image_bar().is_none());
}

fn themed(light: &str, dark: &str) -> String {
    format!(
        "<picture>\n  <source media=\"(prefers-color-scheme: dark)\" srcset=\"{dark}\">\n  \
         <img alt=\"圖說\" src=\"{light}\">\n</picture>\n\n"
    )
}

fn open_light(files: &Files, paths: &[PathBuf]) -> Harness {
    let mut harness = Harness::new(&[]);
    harness.browser.images.cache = Some(DiskCache::new(files.path("image-cache")));
    if harness.browser.dark {
        harness.send(Message::ToggleTheme);
    }
    harness.send(Message::FilesChosen(paths.to_vec()));
    harness
}

#[test]
fn switching_theme_swaps_and_loads_pictures_in_every_tab() {
    let files = Files::new();
    write_png(&files, "l.png", 4, 2);
    write_png(&files, "d.png", 6, 3);
    let docs: Vec<PathBuf> = ["a.md", "b.md", "c.md"]
        .iter()
        .map(|name| files.write(name, &themed("l.png", "d.png")))
        .collect();
    let mut harness = open_light(&files, &docs);
    harness.send(split(SplitMessage::Toggle));
    assert!(shown(&harness).is_some());
    let tabs: Vec<TabId> = harness.browser.tabs.iter().map(|tab| tab.id).collect();
    assert_eq!(tabs.len(), 3);
    let picture_of =
        |harness: &Harness, id, src: &str| match harness.loaded_of(id).page.picture(src) {
            Some(Picture::Ready { size, .. }) => Some(*size),
            _ => None,
        };
    for id in &tabs {
        assert_eq!(
            picture_of(&harness, *id, "l.png"),
            Some(Size::new(4.0, 2.0))
        );
        assert_eq!(harness.loaded_of(*id).page.picture("d.png"), None);
    }
    harness.send(Message::ToggleTheme);
    for id in &tabs {
        let page = &harness.loaded_of(*id).page;
        assert_eq!(
            page.image_sources().into_iter().collect::<Vec<_>>(),
            ["d.png"]
        );
        assert_eq!(
            picture_of(&harness, *id, "d.png"),
            Some(Size::new(6.0, 3.0))
        );
    }
    write_png(&files, "l.png", 8, 5);
    harness.send(Message::ToggleTheme);
    for id in &tabs {
        assert_eq!(
            picture_of(&harness, *id, "l.png"),
            Some(Size::new(8.0, 5.0))
        );
    }
}

#[test]
fn switching_theme_keeps_the_reading_place_and_the_old_picture_until_the_new_one_loads() {
    let files = Files::new();
    write_png(&files, "l.png", 400, 300);
    write_png(&files, "d.png", 400, 40);
    let doc = files.write(
        "a.md",
        &format!(
            "{}{}",
            themed("l.png", "d.png"),
            long_document("甲", &["乙節"])
        ),
    );
    let mut harness = open_light(&files, &[doc]);
    harness.scroll_to(6);
    let (block, within) = harness.top_block();
    assert_eq!(block, 6);
    for _ in 0..3 {
        harness.send(Message::ToggleTheme);
        let (now, offset) = harness.top_block();
        assert_eq!(now, block);
        assert!((offset - within).abs() < 1.0, "{offset} 與 {within}");
    }
    assert_eq!(size(&harness, "d.png"), Some(Size::new(400.0, 40.0)));
    let fresh = files.write("b.md", &themed("l.png", "d.png"));
    let mut harness = open_light(&files, &[fresh]);
    let before = picture(&harness, "l.png");
    let task = harness.browser.update(Message::ToggleTheme);
    assert_eq!(picture(&harness, "d.png"), before);
    harness.drive(task);
    assert_eq!(size(&harness, "d.png"), Some(Size::new(400.0, 40.0)));
}

#[test]
fn themed_web_pictures_never_connect_until_allowed_and_then_only_for_the_chosen_one() {
    let server = TcpListener::bind("127.0.0.1:0").expect("可監聽");
    server.set_nonblocking(true).expect("可設定");
    let base = format!("http://{}", server.local_addr().expect("有位址"));
    let (light, dark) = (format!("{base}/l.png"), format!("{base}/d.png"));
    let files = Files::new();
    let doc = files.write("a.md", &themed(&light, &dark));
    let mut harness = open_light(&files, &[doc]);
    assert_eq!(picture(&harness, &light), Some(Picture::Blocked));
    assert_eq!(picture(&harness, &dark), None);
    assert_eq!(harness.loaded().page.blocked_count(), 1);
    harness.send(Message::ToggleTheme);
    assert_eq!(picture(&harness, &dark), Some(Picture::Blocked));
    assert_eq!(harness.loaded().page.blocked_count(), 1);
    harness.send(Message::Reload);
    harness.send(Message::ToggleTheme);
    assert!(server.accept().is_err(), "沒有允許時不應連線");
    let doc = files.write("b.md", &themed(UNREACHABLE, ALSO_UNREACHABLE));
    harness.send(Message::FilesChosen(vec![doc]));
    harness.send(Message::Page(render::Message::LoadImage(
        UNREACHABLE.to_owned(),
    )));
    assert!(failed(&harness, UNREACHABLE));
    harness.send(Message::ToggleTheme);
    assert_eq!(picture(&harness, ALSO_UNREACHABLE), Some(Picture::Blocked));
    harness.send(Message::Images(ImageMessage::LoadAll));
    assert!(failed(&harness, ALSO_UNREACHABLE));
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app picture_snapshots -- --ignored --nocapture"]
fn report_picture_snapshots() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = std::env::temp_dir()
        .join("voile-snapshots")
        .join("pictures");
    let _ = fs::remove_dir_all(&dir);
    let files = Files::new();
    for (name, document, height) in [
        ("readme", "README.md", 3800.0),
        ("sandbox", "docs/sandbox.md", 1300.0),
    ] {
        let mut harness = open_light(&files, &[repo.join(document)]);
        for theme in ["light", "dark"] {
            let view = harness.browser.view();
            let mut ui = Simulator::with_size(settings(), (1000.0, height), view);
            let colors = harness.view_theme();
            let _ = ui.snapshot(&colors).expect("可截圖");
            std::thread::sleep(UPLOAD_WAIT);
            let snapshot = ui.snapshot(&colors).expect("可截圖");
            let path = dir.join(format!("{name}-{theme}.png"));
            assert!(snapshot.matches_image(&path).expect("可寫入截圖"));
            drop(ui);
            harness.send(Message::ToggleTheme);
        }
    }
    eprintln!("截圖：{}", dir.display());
}
