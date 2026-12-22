mod widths;

use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, renderer};
use iced::{
    Alignment, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, alignment, mouse,
};

use crate::render::Zoom;
use crate::render::select::{Extent, Piece};

const PADDING_X: f32 = 12.0;
const PADDING_Y: f32 = 6.0;
const SEPARATOR: f32 = 1.0;

pub(super) struct Grid<'a, M> {
    aligns: Vec<alignment::Horizontal>,
    cells: Vec<Piece<'a, M>>,
    padding_x: f32,
    padding_y: f32,
}

#[derive(Default)]
struct Metrics {
    columns: Vec<f32>,
    rows: Vec<f32>,
}

pub(super) fn grid<M>(
    aligns: Vec<alignment::Horizontal>,
    cells: Vec<Piece<'_, M>>,
    zoom: Zoom,
) -> Grid<'_, M> {
    Grid {
        aligns,
        cells,
        padding_x: zoom.scale(PADDING_X),
        padding_y: zoom.scale(PADDING_Y),
    }
}

fn gaps(count: usize, padding: f32) -> f32 {
    widths::count(count) * padding * 2.0 + widths::count(count.saturating_sub(1)) * SEPARATOR
}

fn as_widget<'b, M>(cell: &'b Piece<'_, M>) -> &'b dyn Widget<M, Theme, Renderer> {
    cell
}

impl<M> Grid<'_, M> {
    fn column_widths(&self, tree: &mut Tree, renderer: &Renderer, available: f32) -> Vec<f32> {
        let count = self.aligns.len();
        let mut extents = vec![Extent::default(); count];
        for (index, (cell, state)) in self.cells.iter().zip(&mut tree.children).enumerate() {
            let column = &mut extents[index % count];
            *column = column.union(cell.extent(state, renderer));
        }
        widths::distribute(&extents, available - gaps(count, self.padding_x))
    }
}

impl<M> Widget<M, Theme, Renderer> for Grid<'_, M> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Metrics>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Metrics::default())
    }

    fn children(&self) -> Vec<Tree> {
        self.cells
            .iter()
            .map(|cell| Tree::new(as_widget(cell)))
            .collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children_custom(
            &self.cells,
            |state, cell| state.diff(as_widget(cell)),
            |cell| Tree::new(as_widget(cell)),
        );
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let count = self.aligns.len();
        if count == 0 || self.cells.is_empty() {
            return layout::Node::new(Size::ZERO);
        }
        let columns = self.column_widths(tree, renderer, limits.max().width);
        let rows = self.cells.len().div_ceil(count);
        let mut heights = vec![0.0_f32; rows];
        let mut nodes: Vec<layout::Node> = self
            .cells
            .iter_mut()
            .zip(&mut tree.children)
            .enumerate()
            .map(|(index, (cell, state))| {
                let room = Size::new(columns[index % count], f32::INFINITY);
                let node = cell.layout(state, renderer, &layout::Limits::new(Size::ZERO, room));
                let height = &mut heights[index / count];
                *height = height.max(node.size().height);
                node
            })
            .collect();
        let mut y = self.padding_y;
        for (row, line) in nodes.chunks_mut(count).enumerate() {
            let mut x = self.padding_x;
            for ((node, &width), &align) in line.iter_mut().zip(&columns).zip(&self.aligns) {
                node.move_to_mut(Point::new(x, y));
                node.align_mut(
                    Alignment::from(align),
                    Alignment::Start,
                    Size::new(width, heights[row]),
                );
                x += width + self.padding_x * 2.0 + SEPARATOR;
            }
            y += heights[row] + self.padding_y * 2.0 + SEPARATOR;
        }
        let size = Size::new(
            columns.iter().sum::<f32>() + gaps(count, self.padding_x),
            heights.iter().sum::<f32>() + gaps(rows, self.padding_y),
        );
        *tree.state.downcast_mut::<Metrics>() = Metrics {
            columns,
            rows: heights,
        };
        layout::Node::with_children(size, nodes)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.container(None, layout.bounds());
        operation.traverse(&mut |operation| {
            for ((cell, state), layout) in self
                .cells
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
            {
                cell.operate(state, layout, renderer, operation);
            }
        });
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        for ((cell, state), layout) in self
            .cells
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            cell.update(
                state, event, layout, cursor, renderer, clipboard, shell, viewport,
            );
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        if !bounds.intersects(viewport) {
            return;
        }
        for ((cell, state), layout) in self.cells.iter().zip(&tree.children).zip(layout.children())
        {
            cell.draw(state, renderer, theme, style, layout, cursor, viewport);
        }
        let metrics = tree.state.downcast_ref::<Metrics>();
        let color = theme.extended_palette().background.strong.color;
        let mut line = |bounds: Rectangle| {
            renderer::Renderer::fill_quad(
                renderer,
                renderer::Quad {
                    bounds,
                    snap: true,
                    ..renderer::Quad::default()
                },
                color,
            );
        };
        let mut x = bounds.x;
        for width in metrics.columns.iter().rev().skip(1).rev() {
            x += width + self.padding_x * 2.0;
            line(Rectangle::new(
                Point::new(x, bounds.y),
                Size::new(SEPARATOR, bounds.height),
            ));
            x += SEPARATOR;
        }
        let mut y = bounds.y;
        for height in metrics.rows.iter().rev().skip(1).rev() {
            y += height + self.padding_y * 2.0;
            line(Rectangle::new(
                Point::new(bounds.x, y),
                Size::new(bounds.width, SEPARATOR),
            ));
            y += SEPARATOR;
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.cells
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .map(|((cell, state), layout)| {
                cell.mouse_interaction(state, layout, cursor, viewport, renderer)
            })
            .max()
            .unwrap_or_default()
    }
}

impl<'a, M: 'a> From<Grid<'a, M>> for Element<'a, M> {
    fn from(grid: Grid<'a, M>) -> Self {
        Element::new(grid)
    }
}
