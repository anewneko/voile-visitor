use std::fs;
use std::path::{Path, PathBuf};

use iced::Size;
use voile_core::library::Registry;

use super::harness::{Files, Harness};
use crate::browser::Message;
use crate::browser::imaging::ImageMessage;
use crate::browser::library::Libraries;
use crate::images::{DiskCache, sample_png};
use crate::render::{self, Picture};

const UNREACHABLE: &str = "http://127.0.0.1:1/x.png";
const ALSO_UNREACHABLE: &str = "http://127.0.0.1:1/y.png";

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
    assert_eq!(
        picture(&harness, "nope.png"),
        Some(Picture::Failed("找不到檔案".to_owned()))
    );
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
