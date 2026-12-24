use std::path::Path;

use iced::widget::text::{IntoFragment, Wrapping};
use iced::widget::{
    Button, Column, column, container, mouse_area, row, scrollable, space, text, tooltip,
};
use iced::{Center, Element, Fill, Font, padding};
use voile_core::library::{Folder, LibraryEntry};
use voile_core::watch::same_path;

use super::chosen::{TreeItem, choosable};
use super::context::{TreeMenuMessage, TreeTarget};
use super::reveal::{current_id, goal_id, tree_id};
use super::{SIDEBAR_WIDTH, SidebarMessage};
use crate::browser::library::{LibraryMessage, Status, beside};
use crate::browser::tab::Tab;
use crate::browser::view::{faded_text, hint};
use crate::browser::{Browser, Message};
use crate::i18n::Phrase;
use crate::i18n::sidebar::{Tree, TreeMenuItem};
use crate::render;
use crate::theme::{self, ICON_SIZE, Icon, IconShape, Kind, Shape, glyph};

const SIZE: f32 = 13.0;
const CHOSEN_WIDTH: f32 = 1.5;
const INDENT: f32 = 14.0;
const CARET_GAP: f32 = 4.0;
const EDGE: f32 = 4.0;

fn sidebar(message: SidebarMessage) -> Message {
    Message::Sidebar(message)
}

impl Browser {
    pub(in crate::browser) fn sidebar_button(&self) -> Element<'_, Message> {
        let (icon, kind) = if self.sidebar.is_shown() {
            (Icon::SidebarOpen, Kind::Selected)
        } else {
            (Icon::Sidebar, Kind::Icon)
        };
        let toggle = theme::icon_button(icon, IconShape::Medium, kind)
            .on_press(sidebar(SidebarMessage::Toggle));
        tooltip(toggle, hint(Tree::ToggleTip), tooltip::Position::Bottom).into()
    }

    pub(in crate::browser) fn sidebar_view(&self) -> Element<'_, Message> {
        let header = text(Tree::Title)
            .size(SIZE)
            .font(render::ui_bold_font())
            .style(faded_text);
        let entries = self.libraries.entries();
        let body: Element<'_, Message> = if entries.is_empty() {
            self.empty_shelf()
        } else {
            let mut rows = Column::new().spacing(1);
            for entry in entries {
                rows = self.shelf_rows(rows, entry);
            }
            scrollable(rows.padding(padding::right(8)))
                .id(tree_id())
                .height(Fill)
                .into()
        };
        let panel = column![container(header).padding([0, 6]), body]
            .spacing(8)
            .padding(padding::top(12).left(8).bottom(8));
        let panel = container(panel).width(SIDEBAR_WIDTH).height(Fill);
        row![
            self.with_tree_menu(with_context(panel, TreeTarget::Blank)),
            container(column![])
                .width(1)
                .height(Fill)
                .style(theme::style::divider),
        ]
        .into()
    }

    fn empty_shelf(&self) -> Element<'_, Message> {
        let add = theme::button(TreeMenuItem::AddLibrary, Shape::Small, Kind::Primary)
            .on_press_maybe(
                self.libraries
                    .can_add()
                    .then_some(Message::Library(LibraryMessage::Add)),
            );
        column![text(Tree::Empty).size(SIZE).style(faded_text), add]
            .spacing(10)
            .padding([0, 6])
            .into()
    }

    fn shelf_rows<'a>(
        &'a self,
        rows: Column<'a, Message>,
        entry: &'a LibraryEntry,
    ) -> Column<'a, Message> {
        let open = self.sidebar.is_shelf_open(entry.root());
        let toggle = SidebarMessage::Shelf(entry.root().to_path_buf());
        let mark = self.access_mark(entry);
        let root = folder_row(entry.name(), toggle, open, 0, (true, mark), false);
        let root = self.outline_entry(root, entry.root());
        let rows = rows.push(with_context(root, TreeTarget::Shelf(entry.id().clone())));
        if !open {
            return rows;
        }
        match self.sidebar.tree(entry.id()) {
            Some(Ok(tree)) if tree.folders.is_empty() && tree.documents.is_empty() => {
                rows.push(note(Tree::NoDocuments, 1))
            }
            Some(Ok(tree)) => self.folder_children(rows, tree, 1),
            Some(Err(error)) => rows.push(note(&self.shelf_status(entry, Some(error)), 1)),
            None => rows.push(note(&self.shelf_status(entry, None), 1)),
        }
    }

    fn shelf_status(&self, entry: &LibraryEntry, error: Option<&Phrase>) -> Phrase {
        match (self.libraries.status(entry.id()), error) {
            (Status::Opening, _) => Tree::Opening.into(),
            (Status::Scanning { done, total }, _) => Tree::Scanning {
                done: *done,
                total: *total,
            }
            .into(),
            (Status::Ready { .. }, None) => Tree::Listing.into(),
            (Status::Ready { .. }, Some(error)) => Tree::CannotList {
                error: error.clone(),
            }
            .into(),
            (Status::Unavailable { reason, .. } | Status::Failed(reason), _) => {
                Phrase::pending(reason.clone())
            }
        }
    }

    fn folder_children<'a>(
        &'a self,
        mut rows: Column<'a, Message>,
        folder: &'a Folder,
        depth: u16,
    ) -> Column<'a, Message> {
        for child in &folder.folders {
            let open = self.sidebar.is_folder_open(&child.path);
            let toggle = SidebarMessage::Expand(child.path.clone());
            let chosen = self.sidebar.is_chosen(&child.path);
            let item = folder_row(
                child.name.clone(),
                toggle,
                open,
                depth,
                (false, None),
                chosen,
            );
            let item = self.outline_entry(item, &child.path);
            let item = with_context(item, TreeTarget::Folder(child.path.clone()));
            let item = choosable(item, TreeItem::Folder(child.path.clone()));
            rows = rows.push(if self.sidebar.is_goal(&child.path) {
                container(item).id(goal_id()).into()
            } else {
                item
            });
            if open {
                rows = self.folder_children(rows, child, depth + 1);
            }
        }
        let current = self.active_document().map(Tab::path);
        for document in &folder.documents {
            let selected = current.is_some_and(|path| same_path(path, &document.path));
            rows = rows.push(document_row(
                &document.name,
                &document.path,
                depth,
                selected,
                self.sidebar.is_chosen(&document.path),
            ));
        }
        rows
    }
}

fn open_menu(target: TreeTarget) -> Message {
    sidebar(SidebarMessage::Menu(TreeMenuMessage::Open(target)))
}

fn with_context<'a>(
    area: impl Into<Element<'a, Message>>,
    target: TreeTarget,
) -> Element<'a, Message> {
    mouse_area(area).on_right_press(open_menu(target)).into()
}

fn indent(depth: u16) -> f32 {
    f32::from(depth) * INDENT
}

fn tree_row<'a>(
    caret: Option<Icon>,
    icon: Icon,
    name: impl text::IntoFragment<'a>,
    font: Font,
    depth: u16,
    mark: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let caret: Element<'a, Message> = match caret {
        Some(caret) => glyph(caret).into(),
        None => space().width(ICON_SIZE).into(),
    };
    let name = theme::label(name, Shape::Tree)
        .font(font)
        .wrapping(Wrapping::None);
    let name: Element<'a, Message> = match mark {
        Some(mark) => beside(container(name).clip(true), mark).into(),
        None => container(name).width(Fill).clip(true).into(),
    };
    row![
        space().width(indent(depth)),
        caret,
        space().width(CARET_GAP),
        glyph(icon),
        space().width(Shape::Tree.gap()),
        name,
    ]
    .align_y(Center)
    .into()
}

fn tree_button(content: Element<'_, Message>, kind: Kind, chosen: bool) -> Button<'_, Message> {
    theme::shaped(content, Shape::Tree, kind).style(move |theme, status| {
        let mut style = theme::button_style(theme, kind, status, Shape::Tree.radius());
        if chosen {
            style.border.color = theme::scheme(theme).focus;
            style.border.width = CHOSEN_WIDTH;
        }
        style
    })
}

fn folder_row(
    name: String,
    toggle: SidebarMessage,
    open: bool,
    depth: u16,
    (root, mark): (bool, Option<Element<'_, Message>>),
    chosen: bool,
) -> Element<'_, Message> {
    let caret = if open {
        Icon::ChevronDown
    } else {
        Icon::ChevronRight
    };
    let (icon, font) = match (root, open) {
        (true, _) => (Icon::Library, render::ui_bold_font()),
        (false, true) => (Icon::FolderOpen, render::ui_font()),
        (false, false) => (Icon::Folder, render::ui_font()),
    };
    let content = tree_row(Some(caret), icon, name, font, depth, mark);
    tree_button(content, Kind::Text, chosen)
        .on_press(sidebar(toggle))
        .width(Fill)
        .into()
}

fn document_row<'a>(
    name: &'a str,
    path: &Path,
    depth: u16,
    selected: bool,
    chosen: bool,
) -> Element<'a, Message> {
    let font = if selected {
        render::ui_bold_font()
    } else {
        render::ui_font()
    };
    let content = tree_row(None, Icon::Document, name, font, depth, None);
    let item = tree_button(content, Kind::row(selected), chosen)
        .on_press(sidebar(SidebarMessage::Open(path.to_path_buf())))
        .width(Fill);
    let area = mouse_area(item)
        .on_middle_press(sidebar(SidebarMessage::OpenInBackground(
            path.to_path_buf(),
        )))
        .on_right_press(open_menu(TreeTarget::Document(path.to_path_buf())));
    let area = choosable(area, TreeItem::Document(path.to_path_buf()));
    if selected {
        container(area).id(current_id()).into()
    } else {
        area
    }
}

fn note<'a>(message: impl IntoFragment<'a>, depth: u16) -> Element<'a, Message> {
    container(text(message).size(12).style(faded_text))
        .padding(
            padding::left(EDGE + ICON_SIZE + CARET_GAP + indent(depth))
                .top(2)
                .bottom(2),
        )
        .into()
}
