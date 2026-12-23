use std::path::{Path, PathBuf};

use iced::widget::text;
use iced::{Element, Size};
use iced_test::simulator::Simulator;

use super::button_snapshots::{Shot, draw};
use super::harness::{Files, Harness};
use super::search::{settings, type_address, with_libraries};
use super::split::split;
use crate::browser::Message;
use crate::browser::library::{LibraryMessage, Status};
use crate::browser::mode::Mode;
use crate::browser::sidebar::SidebarMessage;
use crate::browser::split::SplitMessage;

const WINDOW: Size = Size::new(1080.0, 720.0);
const SCALE: f32 = 2.0;
const SHOWN_ROOT: &str = r"C:\筆記";
const LIBRARIES: [&str; 2] = ["陽台菜園", "食譜"];
const DOCUMENTS: [(&str, &str); 9] = [
    (
        "陽台菜園/種植行事曆.md",
        include_str!("../../../tests/fixtures/garden/calendar.md"),
    ),
    (
        "陽台菜園/蔬菜/小番茄.md",
        include_str!("../../../tests/fixtures/garden/tomato.md"),
    ),
    (
        "陽台菜園/蔬菜/青江菜.md",
        include_str!("../../../tests/fixtures/garden/greens.md"),
    ),
    (
        "陽台菜園/香草/九層塔.md",
        include_str!("../../../tests/fixtures/garden/basil.md"),
    ),
    (
        "陽台菜園/香草/薄荷.md",
        include_str!("../../../tests/fixtures/garden/mint.md"),
    ),
    (
        "陽台菜園/照顧/澆水.md",
        include_str!("../../../tests/fixtures/garden/watering.md"),
    ),
    (
        "陽台菜園/照顧/堆肥.md",
        include_str!("../../../tests/fixtures/garden/compost.md"),
    ),
    (
        "陽台菜園/紀錄/小番茄日誌.md",
        include_str!("../../../tests/fixtures/garden/diary.md"),
    ),
    (
        "食譜/青醬.md",
        include_str!("../../../tests/fixtures/garden/pesto.md"),
    ),
];

struct Garden {
    files: Files,
    harness: Harness,
}

impl Garden {
    fn new(dark: bool) -> Self {
        let files = Files::new();
        for (relative, contents) in DOCUMENTS {
            files.write(relative, contents);
        }
        let mut harness = with_libraries(&files, &[], &LIBRARIES);
        let entries = harness.browser.libraries.entries().to_vec();
        for (entry, name) in entries.iter().zip(LIBRARIES) {
            let ready = Status::Ready {
                count: DOCUMENTS
                    .iter()
                    .filter(|(relative, _)| relative.starts_with(name))
                    .count(),
                archived: 0,
                rebuilt: false,
            };
            harness.send(Message::Library(LibraryMessage::Worker(
                entry.id().clone(),
                ready,
            )));
        }
        if harness.browser.dark != dark {
            harness.send(Message::ToggleTheme);
        }
        Self { files, harness }
    }

    fn open(&mut self, documents: &[&str]) {
        let paths = documents.iter().map(|path| self.files.path(path)).collect();
        self.harness.send(Message::FilesChosen(paths));
    }

    fn expand(&mut self, folder: &str) {
        let folder = self.files.path(folder);
        self.harness
            .send(Message::Sidebar(SidebarMessage::Expand(folder)));
    }

    fn shoot(&mut self, name: &str) {
        let root = self.files.path("");
        let browser = &mut self.harness.browser;
        browser.status = None;
        let relative = Path::new(&browser.address)
            .strip_prefix(&root)
            .expect("網址列是範例文件");
        browser.address = Path::new(SHOWN_ROOT).join(relative).display().to_string();
        let dark = browser.dark;
        let theme = if dark { "dark" } else { "light" };
        let shot = Shot {
            dark,
            scale: SCALE,
            size: WINDOW,
            cursor: None,
            pressed: false,
            file: images().join(format!("screenshot-{name}-{theme}.png")),
        };
        draw(browser.view(), &shot);
        browser.sync_address();
    }
}

fn images() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

fn browse(dark: bool) {
    let mut garden = Garden::new(dark);
    garden.open(&[
        "陽台菜園/種植行事曆.md",
        "陽台菜園/照顧/澆水.md",
        "食譜/青醬.md",
    ]);
    garden.expand("陽台菜園/蔬菜");
    garden.expand("陽台菜園/香草");
    garden.shoot("browse");
    type_address(&mut garden.harness, "澆水");
    garden.shoot("search");
}

fn edit(dark: bool) {
    let mut garden = Garden::new(dark);
    garden.open(&["陽台菜園/蔬菜/小番茄.md", "陽台菜園/紀錄/小番茄日誌.md"]);
    let harness = &mut garden.harness;
    harness.send(Message::Sidebar(SidebarMessage::Toggle));
    harness.send(split(SplitMessage::Toggle));
    harness.send(split(SplitMessage::Switch));
    harness.send(Message::SetMode(Mode::Source));
    garden.shoot("edit");
}

#[test]
#[ignore = "重新產生 README 的截圖（會改寫 assets/）：cargo test -p voile-app readme_images -- --ignored"]
fn readme_images() {
    let blank: Element<'_, Message> = text("").into();
    drop(Simulator::with_size(settings(), WINDOW, blank));
    for dark in [false, true] {
        browse(dark);
        edit(dark);
    }
}
