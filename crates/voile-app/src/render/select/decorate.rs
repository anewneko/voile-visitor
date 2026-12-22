use iced::advanced::graphics::text::Paragraph;
use iced::advanced::renderer::{self, Renderer as _};
use iced::advanced::text::{Paragraph as _, Span};
use iced::advanced::widget::text::LineHeight;
use iced::{Color, Pixels, Rectangle, Renderer, Size, Vector};

pub(crate) struct Decor<'a, 'b> {
    pub spans: &'a [Span<'b, usize>],
    pub size: f32,
    pub line_height: f32,
    pub text_color: Color,
    pub hovered: Option<usize>,
}

pub(crate) fn decorate(
    renderer: &mut Renderer,
    paragraph: &Paragraph,
    decor: &Decor<'_, '_>,
    translation: Vector,
) {
    for (index, span) in decor.spans.iter().enumerate() {
        let hovered = Some(index) == decor.hovered;
        if span.highlight.is_none() && !span.underline && !span.strikethrough && !hovered {
            continue;
        }
        let regions = paragraph.span_bounds(index);
        if let Some(highlight) = span.highlight {
            for bounds in &regions {
                let bounds = Rectangle::new(
                    bounds.position() - Vector::new(span.padding.left, span.padding.top),
                    bounds.size() + Size::new(span.padding.x(), span.padding.y()),
                );
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: bounds + translation,
                        border: highlight.border,
                        ..renderer::Quad::default()
                    },
                    highlight.background,
                );
            }
        }
        if span.underline || span.strikethrough || hovered {
            let size = span.size.unwrap_or(Pixels(decor.size));
            let line_height = span
                .line_height
                .unwrap_or(LineHeight::Relative(decor.line_height))
                .to_absolute(size);
            let color = span.color.unwrap_or(decor.text_color);
            let baseline = translation + Vector::new(0.0, size.0 + (line_height.0 - size.0) / 2.0);
            for bounds in &regions {
                let mut lines = Vec::new();
                if span.underline || hovered {
                    lines.push(size.0 * 0.08);
                }
                if span.strikethrough {
                    lines.push(size.0 / 2.0);
                }
                for lift in lines {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: Rectangle::new(
                                bounds.position() + baseline - Vector::new(0.0, lift),
                                Size::new(bounds.width, 1.0),
                            ),
                            ..renderer::Quad::default()
                        },
                        color,
                    );
                }
            }
        }
    }
}
