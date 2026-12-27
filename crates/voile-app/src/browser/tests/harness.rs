use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use iced::advanced::widget::Operation;
use iced::advanced::widget::operation::{Outcome, black_box};
use iced::widget::Id;
use iced::widget::text_editor::{self, Edit};
use iced::{Event, Pixels, Point, Rectangle, Size, Task, Theme, mouse, window};
use iced_test::core::input_method::InputMethod;
use iced_test::core::renderer::Headless;
use iced_test::core::{clipboard, time};
use iced_test::futures::futures::StreamExt;
use iced_test::futures::futures::executor::block_on;
use iced_test::runtime::Action;
use iced_test::runtime::clipboard::Action as ClipboardAction;
use iced_test::runtime::task::into_stream;
use iced_test::runtime::user_interface::{Cache, State, UserInterface};
use voile_core::delete::{RecycleError, RecycleFault};
use voile_core::draft::DraftStore;
use voile_core::session::SessionStore;

use crate::browser::input::to_message;
use crate::browser::session::Resume;
use crate::browser::sidebar::reveal::{RowPlace, current_id, row_place};
use crate::browser::tab::{Content, Loaded, Tab, TabId};
use crate::browser::{Browser, Message};
use crate::conflict::{Choice, Prompt};
use crate::editor;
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

pub(super) fn set_aside(path: &Path) -> Result<PathBuf, RecycleError> {
    let mut name = path.file_name().expect("有名稱").to_owned();
    name.push(".recycled");
    let bin = path.with_file_name(name);
    fs::rename(path, &bin)
        .map_err(|error| RecycleError::Failed(RecycleFault::System(error.to_string())))?;
    Ok(bin)
}

fn forced_patience() -> Option<Duration> {
    let millis = std::env::var("VOILE_TEST_PATIENCE_MS").ok()?;
    millis.parse().ok().map(Duration::from_millis)
}

pub(super) struct Harness {
    pub(super) browser: Browser,
    renderer: iced::Renderer,
    cache: Cache,
    drafts: Option<Files>,
    pub(super) longest: Duration,
    pub(super) clipboard: Memory,
}

#[derive(Default)]
pub(super) struct Memory(pub(super) Option<String>);

impl clipboard::Clipboard for Memory {
    fn read(&self, _kind: clipboard::Kind) -> Option<String> {
        self.0.clone()
    }

    fn write(&mut self, _kind: clipboard::Kind, contents: String) {
        self.0 = Some(contents);
    }
}

impl Harness {
    pub(super) fn new(paths: &[PathBuf]) -> Self {
        let drafts = Files::new();
        let mut harness = Self::with_drafts(paths, &drafts.path("drafts"));
        harness.drafts = Some(drafts);
        harness
    }

    pub(super) fn with_drafts(paths: &[PathBuf], drafts: &Path) -> Self {
        Self::with_stores(paths, drafts, None)
    }

    pub(super) fn with_stores(paths: &[PathBuf], drafts: &Path, session: Option<&Path>) -> Self {
        let store = DraftStore::new(drafts.to_path_buf());
        let resume = Resume::load(session.map(|file| SessionStore::new(file.to_path_buf())));
        let (mut browser, task) = Browser::boot(paths, Some(store), resume);
        browser.draft_delay = Duration::ZERO;
        browser.session.delay = Duration::ZERO;
        browser.status_timer.delay = None;
        browser.copied_timer.delay = None;
        browser.recycle = set_aside;
        if let Some(patience) = forced_patience() {
            browser.disk.limit_patience(patience);
        }
        let renderer = block_on(iced::Renderer::new(DEFAULT_FONT, Pixels(16.0), None))
            .expect("可建立無視窗渲染器");
        let mut harness = Self {
            browser,
            renderer,
            cache: Cache::new(),
            drafts: None,
            longest: Duration::ZERO,
            clipboard: Memory::default(),
        };
        harness.drive(task);
        harness
    }

    pub(super) fn send(&mut self, message: Message) {
        let start = time::Instant::now();
        let task = self.browser.update(message);
        self.longest = self.longest.max(start.elapsed());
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
                Action::Clipboard(ClipboardAction::Read { channel, .. }) => {
                    let _ = channel.send(self.clipboard.0.clone());
                }
                Action::Clipboard(ClipboardAction::Write { contents, .. }) => {
                    self.clipboard.0 = Some(contents);
                }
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

    pub(super) fn rebuild(&mut self) {
        let ui = UserInterface::build(
            self.browser.view(),
            WINDOW,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        self.cache = ui.into_cache();
    }

    pub(super) fn interact(&mut self, events: &[Event], cursor: mouse::Cursor) {
        let mut ui = UserInterface::build(
            self.browser.view(),
            WINDOW,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let mut messages = Vec::new();
        let (_, statuses) = ui.update(
            events,
            cursor,
            &mut self.renderer,
            &mut self.clipboard,
            &mut messages,
        );
        self.cache = ui.into_cache();
        let heard = events
            .iter()
            .zip(statuses)
            .filter_map(|(event, status)| to_message(event.clone(), status, window::Id::unique()));
        messages.extend(heard);
        for message in messages {
            self.send(message);
        }
    }

    pub(super) fn layout(&mut self) -> PageLayout {
        self.layout_of(self.active().id)
    }

    pub(super) fn layout_of(&mut self, id: TabId) -> PageLayout {
        let loaded = self.loaded_of(id);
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

    pub(super) fn current_tree_row(&mut self) -> RowPlace {
        self.tree_row(current_id())
    }

    pub(super) fn tree_row(&mut self, id: Id) -> RowPlace {
        let mut find = row_place(id);
        let mut ui = UserInterface::build(
            self.browser.view(),
            WINDOW,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        ui.operate(&self.renderer, &mut black_box(&mut find));
        self.cache = ui.into_cache();
        match find.finish() {
            Outcome::Some(row) => row,
            _ => panic!("檔案樹裡應有這一列"),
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

    pub(super) fn loaded_of(&self, id: TabId) -> &Loaded {
        let tab = self.browser.tab(id).expect("有這個分頁");
        tab.content.loaded().expect("已載入")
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
        matches!(self.active().content, Content::Missing { .. })
    }

    pub(super) fn status(&self) -> String {
        self.browser
            .status
            .as_ref()
            .map_or_else(String::new, ToString::to_string)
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

    pub(super) fn type_at_start(&mut self, block: usize, text: &str) {
        let block = self.loaded().document.blocks()[block].id();
        self.send(Message::Editor(editor::Message::Open {
            block,
            at: Point::ORIGIN,
            size: Size::new(100.0, 20.0),
        }));
        for c in text.chars() {
            let edit = if c == '\n' {
                Edit::Enter
            } else {
                Edit::Insert(c)
            };
            self.send(Message::Editor(editor::Message::Action(
                text_editor::Action::Edit(edit),
            )));
        }
    }

    pub(super) fn store(&self) -> DraftStore {
        self.browser.drafts.clone().expect("有草稿存放處")
    }

    pub(super) fn prompt(&self) -> Option<Prompt> {
        self.loaded().prompt.clone()
    }

    pub(super) fn choose(&mut self, choice: Choice) {
        let id = self.active().id;
        self.send(Message::Prompt(id, choice));
    }
}

pub(super) fn double_click_elapsed() -> Event {
    Event::Window(window::Event::RedrawRequested(
        time::Instant::now() + Duration::from_secs(10),
    ))
}
