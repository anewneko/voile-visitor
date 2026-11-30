mod blocks;
#[cfg(test)]
mod harness;
#[cfg(test)]
mod ime_tests;
mod nav;
#[cfg(test)]
mod perf_tests;
mod sample;
#[cfg(test)]
mod ui_tests;
mod view;

use std::collections::HashMap;
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use iced::widget::{markdown, operation, text_editor};
use iced::{Font, Subscription, Task, keyboard};

use nav::{History, LinkTarget};

pub const DEFAULT_FONT: Font = Font::with_name("Microsoft JhengHei");
pub const EDITOR_ID: &str = "block-editor";

pub fn main() -> iced::Result {
    iced::application(App::boot, App::update, App::view)
        .title(App::title)
        .subscription(App::subscription)
        .default_font(DEFAULT_FONT)
        .window_size((1000.0, 800.0))
        .run()
}

pub struct Block {
    pub range: Range<usize>,
    pub items: Vec<markdown::Item>,
}

pub struct Editing {
    pub index: usize,
    pub content: text_editor::Content,
}

struct Document {
    source: String,
    disk: String,
}

pub struct App {
    path: PathBuf,
    doc: Document,
    blocks: Vec<Block>,
    editing: Option<Editing>,
    raw: Option<text_editor::Content>,
    history: History,
    cache: HashMap<PathBuf, Document>,
    status: String,
    parse_time: Duration,
    line_count: usize,
}

#[derive(Debug, Clone)]
pub enum Message {
    Edit(usize),
    EditorAction(text_editor::Action),
    Commit,
    Cancel,
    Link(markdown::Uri),
    Back,
    Forward,
    ToggleRaw,
    RawAction(text_editor::Action),
}

impl App {
    fn boot() -> Self {
        let requested = std::env::args_os().nth(1).map(PathBuf::from);
        let path = match requested {
            Some(path) => Ok(path),
            None => sample::prepare().map_err(|err| format!("無法建立範例檔：{err}")),
        };
        match path.and_then(|path| load(&path).map(|doc| (path, doc))) {
            Ok((path, doc)) => Self::with_document(path, doc.source, doc.disk),
            Err(err) => {
                let mut app = Self::with_document(PathBuf::new(), String::new(), String::new());
                app.status = err;
                app
            }
        }
    }

    pub fn with_document(path: PathBuf, source: String, disk: String) -> Self {
        let mut app = Self {
            path,
            doc: Document { source, disk },
            blocks: Vec::new(),
            editing: None,
            raw: None,
            history: History::default(),
            cache: HashMap::new(),
            status: String::new(),
            parse_time: Duration::ZERO,
            line_count: 0,
        };
        app.rebuild();
        app
    }

    fn title(&self) -> String {
        format!("WP0 區塊編輯原型 - {}", self.path.display())
    }

    fn subscription(_: &Self) -> Subscription<Message> {
        keyboard::listen().filter_map(|event| match event {
            keyboard::Event::KeyPressed { key, modifiers, .. } if modifiers.alt() => match key {
                keyboard::Key::Named(keyboard::key::Named::ArrowLeft) => Some(Message::Back),
                keyboard::Key::Named(keyboard::key::Named::ArrowRight) => Some(Message::Forward),
                _ => None,
            },
            _ => None,
        })
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Edit(index) => return self.start_editing(index),
            Message::EditorAction(action) => {
                if let Some(editing) = &mut self.editing {
                    editing.content.perform(action);
                }
            }
            Message::Commit => self.commit(),
            Message::Cancel => self.editing = None,
            Message::Link(url) => self.follow(&url),
            Message::Back => {
                if let Some(path) = self.history.back(self.path.clone()) {
                    self.switch_to(path);
                }
            }
            Message::Forward => {
                if let Some(path) = self.history.forward(self.path.clone()) {
                    self.switch_to(path);
                }
            }
            Message::ToggleRaw => self.toggle_raw(),
            Message::RawAction(action) => {
                if let Some(raw) = &mut self.raw {
                    raw.perform(action);
                }
            }
        }
        Task::none()
    }

    fn start_editing(&mut self, index: usize) -> Task<Message> {
        let target = match self.editing.as_ref().map(|editing| editing.index) {
            Some(current) if current == index => return Task::none(),
            Some(current) => {
                let before = self.blocks.len();
                self.commit();
                if index > current {
                    (index + self.blocks.len()).saturating_sub(before)
                } else {
                    index
                }
            }
            None => index,
        };
        let Some(block) = self.blocks.get(target) else {
            return Task::none();
        };
        let content = text_editor::Content::with_text(&self.doc.source[block.range.clone()]);
        self.editing = Some(Editing {
            index: target,
            content,
        });
        operation::focus(EDITOR_ID)
    }

    fn commit(&mut self) {
        let Some(editing) = self.editing.take() else {
            return;
        };
        let Some(block) = self.blocks.get(editing.index) else {
            return;
        };
        let range = block.range.clone();
        let edited = editing.content.text();
        if edited != self.doc.source[range.clone()] {
            self.doc.source = blocks::splice(&self.doc.source, range, &edited);
            self.rebuild();
        }
    }

    fn toggle_raw(&mut self) {
        if let Some(raw) = self.raw.take() {
            let edited = raw.text();
            if edited != self.doc.source {
                self.doc.source = edited;
                self.rebuild();
            }
        } else {
            self.commit();
            self.raw = Some(text_editor::Content::with_text(&self.doc.source));
        }
    }

    fn follow(&mut self, url: &str) {
        self.commit();
        match nav::resolve(&self.path, url) {
            LinkTarget::File { path, anchor } => {
                if self.cache.contains_key(&path) || path.is_file() {
                    self.history.visit(self.path.clone());
                    self.switch_to(path);
                    if let Some(anchor) = anchor {
                        self.status = format!("錨點 #{anchor}：原型未實作捲動定位");
                    }
                } else {
                    self.status = format!("找不到：{}", path.display());
                }
            }
            LinkTarget::Anchor(anchor) => {
                self.status = format!("錨點 #{anchor}：原型未實作捲動定位");
            }
            LinkTarget::External(url) => self.status = format!("外部連結（原型不開啟）：{url}"),
        }
    }

    fn switch_to(&mut self, path: PathBuf) {
        self.commit();
        if let Some(raw) = self.raw.take() {
            self.doc.source = raw.text();
        }
        let next = match self.cache.remove(&path) {
            Some(doc) => doc,
            None => match load(&path) {
                Ok(doc) => doc,
                Err(err) => {
                    self.status = err;
                    return;
                }
            },
        };
        let previous = std::mem::replace(&mut self.doc, next);
        let previous_path = std::mem::replace(&mut self.path, path);
        self.cache.insert(previous_path, previous);
        self.status.clear();
        self.rebuild();
    }

    fn rebuild(&mut self) {
        let started = Instant::now();
        let source = &self.doc.source;
        self.blocks = blocks::split(source)
            .into_iter()
            .map(|range| Block {
                items: markdown::parse(&source[range.clone()]).collect(),
                range,
            })
            .collect();
        self.line_count = source.lines().count();
        self.parse_time = started.elapsed();
    }

    pub fn source(&self) -> &str {
        &self.doc.source
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn status(&self) -> &str {
        &self.status
    }
}

fn load(path: &Path) -> Result<Document, String> {
    let source =
        fs::read_to_string(path).map_err(|err| format!("無法讀取 {}：{err}", path.display()))?;
    Ok(Document {
        disk: source.clone(),
        source,
    })
}
