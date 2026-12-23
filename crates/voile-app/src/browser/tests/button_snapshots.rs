use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::time::Instant;

use iced::advanced::clipboard;
use iced::advanced::renderer::{Headless, Style};
use iced::widget::button::Status;
use iced::widget::{column, container, row, text};
use iced::{Center, Element, Event, Fill, Point, Renderer, Size, mouse, window};
use iced_test::futures::futures::executor::block_on;
use iced_test::runtime::user_interface::{Cache, UserInterface};
use iced_test::simulator::Simulator;

use super::harness::{Files, Harness};
use super::icons::icons;
use super::search::{index, settings, with_libraries};
use super::tagging::tag;
use crate::browser::Message;
use crate::browser::bookmarks::BookmarkMessage;
use crate::browser::library::LibraryMessage;
use crate::browser::menu::MenuMessage;
use crate::browser::organize::{OrganizeMessage, Start};
use crate::browser::settings::{Section, SettingsMessage};
use crate::browser::tagging::TagMessage;
use crate::conflict::Choice;
use crate::render::DEFAULT_FONT;
use crate::theme::{self, Button, Icon, IconShape, Kind, Shape, button_style};

const WINDOW: Size = Size::new(960.0, 660.0);

pub(super) struct Shot {
    pub(super) dark: bool,
    pub(super) scale: f32,
    pub(super) size: Size,
    pub(super) cursor: Option<Point>,
    pub(super) pressed: bool,
    pub(super) file: PathBuf,
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "截圖尺寸是小的正數"
)]
pub(super) fn paint<'a>(
    element: impl Into<Element<'a, Message>>,
    shot: &Shot,
) -> (Size<u32>, Vec<u8>) {
    let mut renderer: Renderer =
        block_on(<Renderer as Headless>::new(DEFAULT_FONT, 16.0.into(), None)).expect("繪圖器");
    let mut ui = UserInterface::build(element, shot.size, Cache::default(), &mut renderer);
    let cursor = shot
        .cursor
        .map_or(mouse::Cursor::Unavailable, mouse::Cursor::Available);
    let mut events = Vec::new();
    if let Some(position) = shot.cursor {
        events.push(Event::Mouse(mouse::Event::CursorMoved { position }));
    }
    if shot.pressed {
        events.push(Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left,
        )));
    }
    let redraw = Event::Window(window::Event::RedrawRequested(Instant::now()));
    for event in events.into_iter().chain([redraw]) {
        let _ = ui.update(
            &[event],
            cursor,
            &mut renderer,
            &mut clipboard::Null,
            &mut Vec::new(),
        );
    }
    let theme = theme::theme(shot.dark);
    let scheme = theme::scheme(&theme);
    let style = Style {
        text_color: scheme.text,
    };
    ui.draw(&mut renderer, &theme, &style, cursor);
    let pixels = Size::new(
        (shot.size.width * shot.scale).round() as u32,
        (shot.size.height * shot.scale).round() as u32,
    );
    let rgba = renderer.screenshot(pixels, shot.scale, scheme.window);
    (pixels, rgba)
}

pub(super) fn draw<'a>(element: impl Into<Element<'a, Message>>, shot: &Shot) {
    let (pixels, rgba) = paint(element, shot);
    let file = BufWriter::new(File::create(&shot.file).expect("可建立"));
    let mut encoder = png::Encoder::new(file, pixels.width, pixels.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("可寫入");
    writer.write_image_data(&rgba).expect("可寫入");
}

fn forced(
    button: Button<'_, Message>,
    kind: Kind,
    radius: iced::border::Radius,
    status: Status,
) -> Element<'_, Message> {
    button
        .style(move |theme, _| button_style(theme, kind, status, radius))
        .into()
}

fn sheet<'a>() -> Element<'a, Message> {
    let states = [
        Status::Active,
        Status::Hovered,
        Status::Pressed,
        Status::Disabled,
    ];
    let named = [
        ("主要", "儲存", Kind::Primary),
        ("一般", "保留草稿", Kind::Secondary),
        ("文字", "關於", Kind::Text),
        ("危險", "捨棄", Kind::Danger),
        ("選用中", "深色", Kind::Selected),
    ];
    let line = |name: &'a str, cells: Vec<Element<'a, Message>>| {
        let cells = cells
            .into_iter()
            .map(|cell| container(cell).width(150).into());
        row![text(name).size(13).width(90), row(cells)]
            .align_y(Center)
            .into()
    };
    let mut lines: Vec<Element<'a, Message>> = Vec::new();
    for (name, label, kind) in named {
        let cell = |status| {
            let shape = Shape::Medium;
            forced(
                theme::button(label, shape, kind),
                kind,
                shape.radius(),
                status,
            )
        };
        lines.push(line(name, states.map(cell).into()));
    }
    for (name, kind) in [("列", Kind::Text), ("選取列", Kind::SelectedRow)] {
        let cell = |status| {
            let shape = Shape::Tree;
            let button = theme::button_with(Icon::Document, "書庫索引.md", shape, kind);
            forced(button, kind, shape.radius(), status)
        };
        lines.push(line(name, states.map(cell).into()));
    }
    for (name, icon, kind) in [
        ("圖示", Icon::Back, Kind::Icon),
        ("圖示選用中", Icon::BookmarkFilled, Kind::Selected),
    ] {
        let cell = |status| {
            let button = theme::icon_button(icon, IconShape::Medium, kind);
            forced(button, kind, Shape::Medium.radius(), status)
        };
        lines.push(line(name, states.map(cell).into()));
    }
    let sizes = row![
        theme::button_with(Icon::OpenFile, "開啟檔案…", Shape::Large, Kind::Primary)
            .on_press(Message::Back),
        theme::button_with(Icon::Reload, "重新載入", Shape::Medium, Kind::Secondary)
            .on_press(Message::Back),
        theme::button_with(Icon::Plus, "加入", Shape::Small, Kind::Secondary)
            .on_press(Message::Back),
        theme::segments(
            ["編輯", "鎖定", "原始文字"].map(|name| (name, Message::Back)),
            1,
            |_, part| part,
        ),
        theme::removable_chip("筆記", true).on_press(Message::Back),
    ]
    .spacing(10)
    .align_y(Center);
    lines.push(sizes.into());
    let every = Icon::ALL.iter().map(|icon| theme::glyph(*icon).into());
    lines.push(row(every).spacing(4).into());
    container(column(lines).spacing(8))
        .padding(16)
        .width(Fill)
        .height(Fill)
        .style(theme::style::reading)
        .into()
}

fn scenes(dir: &Path, dark: bool, scale: f32) {
    let files = Files::new();
    files.write("我的書庫/日記/十二月.md", "# 十二月\n");
    files.write("我的書庫/筆記/安裝指南.md", "# 安裝指南\n");
    files.write("我的書庫/讀書筆記.md", "# 讀書筆記\n");
    let source = "---\ntags: [筆記, 導覽]\n---\n# 書庫索引\n\n從這裡開啟文件。\n\n[讀書筆記](../讀書筆記.md)\n";
    let paths = [
        files.write("我的書庫/筆記/書庫索引.md", source),
        files.path("我的書庫/筆記/安裝指南.md"),
    ];
    let mut harness = with_libraries(&files, &paths, &["我的書庫"]);
    index(&harness);
    let task = harness.browser.refresh_tree();
    harness.drive(task);
    if harness.browser.dark != dark {
        harness.send(Message::ToggleTheme);
    }
    let [first, second] = [harness.browser.tabs[0].id, harness.browser.tabs[1].id];
    harness.send(Message::TabPressed(second));
    harness.send(Message::ToggleLock);
    harness.send(Message::TabPressed(first));
    harness.send(Message::DragEnded);
    harness.send(Message::Bookmarks(BookmarkMessage::Toggle));
    let shoot = |harness: &Harness, name: &str, cursor: Option<Point>, pressed: bool| {
        let theme = if dark { "dark" } else { "light" };
        let shot = Shot {
            dark,
            scale,
            size: WINDOW,
            cursor,
            pressed,
            file: dir.join(format!("{name}-{theme}-{}.png", scale * 100.0)),
        };
        draw(harness.browser.view(), &shot);
    };
    let back = icons(&harness.browser, Icon::Plus)[0].center();
    shoot(&harness, "main-hover", Some(back), false);
    let library = icons(&harness.browser, Icon::Folder)[0].center();
    shoot(&harness, "main-press", Some(library), true);
    harness.type_at_start(3, "新");
    harness.send(Message::Menu(MenuMessage::Open));
    harness.send(Message::Menu(MenuMessage::Highlight(8)));
    shoot(&harness, "menu", None, false);
    harness.send(Message::Menu(MenuMessage::Close));
    harness.send(Message::CloseTab(first));
    shoot(&harness, "prompt", None, false);
    harness.choose(Choice::Cancel);
    harness.send(Message::Library(LibraryMessage::Open));
    shoot(&harness, "library", None, false);
    tag(&mut harness, TagMessage::Filter("筆記".to_owned()));
    shoot(&harness, "search", None, false);
    harness.send(Message::Settings(SettingsMessage::Open(
        Section::Appearance,
    )));
    shoot(&harness, "settings", None, false);
    harness.send(Message::CloseDialog);
    fs::write(&paths[0], "# 書庫索引\n\n別人改的。\n").expect("可寫入");
    harness.send(Message::Save);
    harness.choose(Choice::Compare);
    harness.choose(Choice::Pick(0, voile_core::diff::Side::Mine));
    shoot(&harness, "compare", None, false);
    harness.choose(Choice::Cancel);
    harness.choose(Choice::TakeFile);
    harness.send(Message::Organize(OrganizeMessage::Start(Start::Merge)));
    shoot(&harness, "merge", None, false);
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app button_snapshots -- --ignored --nocapture"]
fn button_snapshots() {
    let dir = std::env::temp_dir().join("voile-wpae-snapshots");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("可建立資料夾");
    let blank: Element<'_, Message> = text("").into();
    drop(Simulator::with_size(settings(), WINDOW, blank));
    for dark in [false, true] {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            scenes(&dir, dark, scale);
            let theme = if dark { "dark" } else { "light" };
            let shot = Shot {
                dark,
                scale,
                size: Size::new(840.0, 420.0),
                cursor: None,
                pressed: false,
                file: dir.join(format!("states-{theme}-{}.png", scale * 100.0)),
            };
            draw(sheet(), &shot);
        }
    }
    eprintln!("截圖：{}", dir.display());
}
