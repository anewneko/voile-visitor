use std::sync::LazyLock;

use iced::advanced::svg::{Handle, Renderer as _, Svg};
use iced::advanced::widget::{Id, Operation, Tree};
use iced::advanced::{Layout, Widget, layout, renderer};
use iced::{Color, Element, Length, Rectangle, Renderer, Size, Theme, mouse};

pub(crate) const ICON_SIZE: f32 = 16.0;

macro_rules! icons {
    ($($name:ident => $file:literal),+ $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub(crate) enum Icon {
            $($name),+
        }

        static HANDLES: LazyLock<Vec<Handle>> = LazyLock::new(|| {
            vec![$(Handle::from_memory(
                include_bytes!(concat!("../../assets/icons/", $file, ".svg")).as_slice(),
            )),+]
        });

        impl Icon {
            #[cfg(test)]
            pub(crate) const ALL: &[Self] = &[$(Self::$name),+];

            pub(crate) const fn id(self) -> Id {
                match self {
                    $(Self::$name => Id::new(concat!("icon-", $file))),+
                }
            }
        }
    };
}

icons! {
    About => "about",
    Ai => "ai",
    Archive => "archive",
    ArrowDown => "arrow-down",
    ArrowUp => "arrow-up",
    Back => "back",
    Bookmark => "bookmark",
    BookmarkFilled => "bookmark-filled",
    Bookmarks => "bookmarks",
    Check => "check",
    ChevronDown => "chevron-down",
    ChevronRight => "chevron-right",
    Close => "close",
    Compare => "compare",
    Copy => "copy",
    Document => "document",
    Folder => "folder",
    FolderOpen => "folder-open",
    Forward => "forward",
    History => "history",
    Library => "library",
    Lock => "lock",
    Merge => "merge",
    Minus => "minus",
    More => "more",
    MoveSection => "move-section",
    OpenFile => "open-file",
    Plus => "plus",
    Reload => "reload",
    Rename => "rename",
    Save => "save",
    Search => "search",
    Settings => "settings",
    Sidebar => "sidebar",
    SidebarOpen => "sidebar-open",
    Split => "split",
    Tag => "tag",
    Unsaved => "unsaved",
}

type Tint<'a> = Box<dyn Fn(&Theme) -> Color + 'a>;

pub(crate) struct Glyph<'a> {
    icon: Icon,
    tint: Option<Tint<'a>>,
}

pub(crate) fn glyph<'a>(icon: Icon) -> Glyph<'a> {
    Glyph { icon, tint: None }
}

impl<'a> Glyph<'a> {
    pub(crate) fn tint(self, tint: impl Fn(&Theme) -> Color + 'a) -> Self {
        Self {
            tint: Some(Box::new(tint)),
            ..self
        }
    }
}

impl<M> Widget<M, Theme, Renderer> for Glyph<'_> {
    fn size(&self) -> Size<Length> {
        Size::new(ICON_SIZE.into(), ICON_SIZE.into())
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, ICON_SIZE, ICON_SIZE)
    }

    fn operate(
        &mut self,
        _tree: &mut Tree,
        layout: Layout<'_>,
        _renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.container(Some(&self.icon.id()), layout.bounds());
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let color = self
            .tint
            .as_ref()
            .map_or(style.text_color, |tint| tint(theme));
        let image = Svg::new(HANDLES[self.icon as usize].clone())
            .color(Color { a: 1.0, ..color })
            .opacity(color.a);
        renderer.draw_svg(image, layout.bounds(), layout.bounds());
    }
}

impl<'a, M: 'a> From<Glyph<'a>> for Element<'a, M> {
    fn from(glyph: Glyph<'a>) -> Self {
        Element::new(glyph)
    }
}
