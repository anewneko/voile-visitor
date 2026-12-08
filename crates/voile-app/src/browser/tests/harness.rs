use std::fmt::Write;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use iced::advanced::widget::Operation;
use iced::advanced::widget::operation::{Outcome, black_box};
use iced::{Event, Pixels, Rectangle, Size, Task, Theme, mouse, window};
use iced_test::core::input_method::InputMethod;
use iced_test::core::renderer::Headless;
use iced_test::core::{clipboard, time};
use iced_test::futures::futures::StreamExt;
use iced_test::futures::futures::executor::block_on;
use iced_test::runtime::Action;
use iced_test::runtime::task::into_stream;
use iced_test::runtime::user_interface::{Cache, State, UserInterface};

use crate::browser::tab::{Content, Loaded, Tab};
use crate::browser::{Browser, Message};
use crate::render::{DEFAULT_FONT, PageLayout};

const WINDOW: Size = Size::new(1000.0, 700.0);

pub(super) struct Files {
    root: PathBuf,
}

impl Files {
    pub(super) fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "voile-wp4-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("可建立暫存資料夾");
        Self { root }
    }

    pub(super) fn write(&self, relative: &str, contents: &str) -> PathBuf {
        let path = self.path(relative);
        fs::create_dir_all(path.parent().expect("有上層資料夾")).expect("可建立資料夾");
        fs::write(&path, contents).expect("可寫入");
        path
    }

    pub(super) fn path(&self, relative: &str) -> PathBuf {
        relative
            .split('/')
            .fold(self.root.clone(), |path, part| path.join(part))
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

pub(super) fn long_document(title: &str, headings: &[&str]) -> String {
    let mut source = format!("# {title}\n\n");
    for heading in headings {
        for index in 0..25 {
            writeln!(source, "第 {index} 段：為了讓頁面夠長，這裡放一些文字。\n").unwrap();
        }
        writeln!(source, "## {heading}\n").unwrap();
    }
    for index in 0..25 {
        writeln!(source, "後記 {index}：讓最後的標題也能捲到頂端。\n").unwrap();
    }
    source.push_str("結尾段落。\n");
    source
}

pub(super) struct Harness {
    pub(super) browser: Browser,
    renderer: iced::Renderer,
    cache: Cache,
}

impl Harness {
    pub(super) fn new(paths: &[PathBuf]) -> Self {
        let (browser, task) = Browser::boot(paths);
        let renderer = block_on(iced::Renderer::new(DEFAULT_FONT, Pixels(16.0), None))
            .expect("可建立無視窗渲染器");
        let mut harness = Self {
            browser,
            renderer,
            cache: Cache::new(),
        };
        harness.drive(task);
        harness
    }

    pub(super) fn send(&mut self, message: Message) {
        let task = self.browser.update(message);
        self.drive(task);
    }

    pub(super) fn drive(&mut self, task: Task<Message>) {
        let Some(mut stream) = into_stream(task) else {
            return;
        };
        while let Some(action) = block_on(stream.next()) {
            match action {
                Action::Output(message) => self.send(message),
                Action::Widget(mut operation) => self.operate(operation.as_mut()),
                _ => {}
            }
        }
    }

    fn operate(&mut self, operation: &mut dyn Operation) {
        let mut ui = UserInterface::build(
            self.browser.view(),
            WINDOW,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        ui.operate(&self.renderer, operation);
        let next = match operation.finish() {
            Outcome::Chain(next) => Some(next),
            Outcome::None | Outcome::Some(()) => None,
        };
        self.cache = ui.into_cache();
        if let Some(mut next) = next {
            self.operate(next.as_mut());
        }
    }

    pub(super) fn layout(&mut self) -> PageLayout {
        let tab = self.browser.active_tab().expect("有目前分頁");
        let loaded = tab.content.loaded().expect("目前分頁已載入文件");
        let mut measure = loaded.page.measure_operation();
        let mut ui = UserInterface::build(
            self.browser.view(),
            WINDOW,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        ui.operate(&self.renderer, &mut black_box(&mut measure));
        self.cache = ui.into_cache();
        match measure.finish() {
            Outcome::Some(layout) => layout,
            _ => panic!("量測應有結果"),
        }
    }

    pub(super) fn input_method_cursor(&mut self) -> Option<Rectangle> {
        let mut ui = UserInterface::build(
            self.browser.view(),
            WINDOW,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let redraw = Event::Window(window::Event::RedrawRequested(time::Instant::now()));
        let mut messages = Vec::new();
        let (state, _) = ui.update(
            &[redraw],
            mouse::Cursor::Unavailable,
            &mut self.renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        self.cache = ui.into_cache();
        match state {
            State::Updated {
                input_method: InputMethod::Enabled { cursor, .. },
                ..
            } => Some(cursor),
            _ => None,
        }
    }

    pub(super) fn loaded(&self) -> &Loaded {
        self.active().content.loaded().expect("已載入")
    }

    pub(super) fn top_block(&mut self) -> (usize, f32) {
        self.layout().top_block().expect("頁面有區塊")
    }

    pub(super) fn scroll_to(&mut self, block: usize) {
        let task = {
            let loaded = self.active().content.loaded().expect("已載入");
            loaded.page.scroll_to_block(block, 0.0)
        };
        self.drive(task);
    }

    pub(super) fn active(&self) -> &Tab {
        self.browser.active_tab().expect("有目前分頁")
    }

    pub(super) fn active_path(&self) -> PathBuf {
        self.active().path().to_path_buf()
    }

    pub(super) fn tab_paths(&self) -> Vec<PathBuf> {
        self.browser
            .tabs
            .iter()
            .map(|tab| tab.path().to_path_buf())
            .collect()
    }

    pub(super) fn is_missing(&self) -> bool {
        matches!(self.active().content, Content::Missing)
    }

    pub(super) fn status(&self) -> &str {
        self.browser.status.as_deref().unwrap_or("")
    }

    pub(super) fn heading_block(&self, heading: &str) -> usize {
        let loaded = self.active().content.loaded().expect("已載入");
        loaded
            .document
            .blocks()
            .iter()
            .position(|block| block.heading_text() == Some(heading))
            .expect("有這個標題")
    }

    pub(super) fn view_theme(&self) -> Theme {
        self.browser.theme()
    }
}
