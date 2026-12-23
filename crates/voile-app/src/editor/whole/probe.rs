use iced::advanced::graphics::text::{Editor, Paragraph, cosmic_text};
use iced::advanced::renderer::{Quad, Renderer};
use iced::advanced::text::{self, Text};
use iced::advanced::{graphics, image};
use iced::{Background, Color, Font, Pixels, Point, Rectangle, Transformation};

use crate::render::{CODE_SIZE, mono_font};

enum Step {
    Quad(Box<(Quad, Background)>),
    Text(Point, Color, Rectangle),
}

#[derive(Default)]
pub(in crate::editor) struct Probe {
    steps: Vec<Step>,
    editor: Option<graphics::text::editor::Weak>,
}

impl Probe {
    pub(super) fn replay(self, renderer: &mut iced::Renderer) {
        let editor = self.editor.and_then(|editor| editor.upgrade());
        for step in self.steps {
            match step {
                Step::Quad(filled) => renderer.fill_quad(filled.0, filled.1),
                Step::Text(at, color, clip) => {
                    if let Some(editor) = &editor {
                        text::Renderer::fill_editor(renderer, editor, at, color, clip);
                    }
                }
            }
        }
    }

    pub(super) fn with_buffer<T>(&self, read: impl FnOnce(&cosmic_text::Buffer) -> T) -> Option<T> {
        let editor = self.editor.as_ref()?.upgrade()?;
        Some(read(editor.buffer()))
    }
}

impl Renderer for Probe {
    fn start_layer(&mut self, _bounds: Rectangle) {}

    fn end_layer(&mut self) {}

    fn start_transformation(&mut self, _transformation: Transformation) {}

    fn end_transformation(&mut self) {}

    fn fill_quad(&mut self, quad: Quad, background: impl Into<Background>) {
        self.steps
            .push(Step::Quad(Box::new((quad, background.into()))));
    }

    fn reset(&mut self, _new_bounds: Rectangle) {
        self.steps.clear();
    }

    fn allocate_image(
        &mut self,
        _handle: &image::Handle,
        _callback: impl FnOnce(Result<image::Allocation, image::Error>) + Send + 'static,
    ) {
    }
}

impl text::Renderer for Probe {
    type Font = Font;
    type Paragraph = Paragraph;
    type Editor = Editor;

    const ICON_FONT: Font = <iced::Renderer as text::Renderer>::ICON_FONT;
    const CHECKMARK_ICON: char = <iced::Renderer as text::Renderer>::CHECKMARK_ICON;
    const ARROW_DOWN_ICON: char = <iced::Renderer as text::Renderer>::ARROW_DOWN_ICON;
    const SCROLL_UP_ICON: char = <iced::Renderer as text::Renderer>::SCROLL_UP_ICON;
    const SCROLL_DOWN_ICON: char = <iced::Renderer as text::Renderer>::SCROLL_DOWN_ICON;
    const SCROLL_LEFT_ICON: char = <iced::Renderer as text::Renderer>::SCROLL_LEFT_ICON;
    const SCROLL_RIGHT_ICON: char = <iced::Renderer as text::Renderer>::SCROLL_RIGHT_ICON;
    const ICED_LOGO: char = <iced::Renderer as text::Renderer>::ICED_LOGO;

    fn default_font(&self) -> Font {
        mono_font()
    }

    fn default_size(&self) -> Pixels {
        CODE_SIZE.into()
    }

    fn fill_paragraph(&mut self, _: &Paragraph, _: Point, _: Color, _: Rectangle) {}

    fn fill_editor(&mut self, editor: &Editor, at: Point, color: Color, clip: Rectangle) {
        self.editor = Some(editor.downgrade());
        self.steps.push(Step::Text(at, color, clip));
    }

    fn fill_text(&mut self, _: Text<String, Font>, _: Point, _: Color, _: Rectangle) {}
}
