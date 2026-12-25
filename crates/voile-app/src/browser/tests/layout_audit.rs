use std::fmt;

use iced::advanced::graphics::text::Paragraph;
use iced::advanced::text::{LineHeight, Paragraph as _, Shaping, Text, Wrapping};
use iced::advanced::widget::Operation;
use iced::advanced::widget::operation::{Scrollable, TextInput};
use iced::widget::Id;
use iced::{Element, Font, Pixels, Rectangle, Size, Vector, alignment};
use iced_test::core::renderer::Headless;
use iced_test::futures::futures::executor::block_on;
use iced_test::runtime::user_interface::{Cache, UserInterface};

use super::harness::Harness;
use crate::render::{heading_font, mono_font, ui_bold_font, ui_font};

const SLACK: f32 = 1.0;
const GLYPH: f32 = 16.0;
const USABLE_INPUT: f32 = 48.0;
const BUTTON_LINES: [(f32, f32); 3] = [(16.0, 20.0), (14.0, 18.0), (13.0, 16.0)];
const BUTTON_PADDING: [[f32; 2]; 6] = [
    [8.0, 18.0],
    [6.0, 14.0],
    [6.0, 12.0],
    [5.0, 10.0],
    [4.0, 10.0],
    [4.0, 8.0],
];
const ONE_LINE: f32 = 21.0;
const SIZES: [f32; 14] = [
    11.0, 12.0, 13.0, 14.0, 15.0, 16.0, 17.0, 18.0, 20.0, 22.0, 24.0, 26.0, 28.0, 32.0,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Fault {
    Squeezed,
    TooWide,
    Outside,
    NarrowInput,
    Folded,
}

#[derive(Debug, Clone)]
pub(super) struct Problem {
    pub(super) fault: Fault,
    pub(super) text: String,
    bounds: Rectangle,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Rectangle {
            x,
            y,
            width,
            height,
        } = self.bounds;
        write!(
            f,
            "{:?} {:?} ({x:.0},{y:.0} {width:.0}x{height:.0})",
            self.fault, self.text
        )
    }
}

struct Shown {
    text: String,
    bounds: Rectangle,
    clip: Rectangle,
}

#[derive(Default)]
struct Collector {
    clips: Vec<Rectangle>,
    next: Option<Rectangle>,
    shown: Vec<Shown>,
    inputs: Vec<Rectangle>,
    gone: Vec<Rectangle>,
}

impl Operation for Collector {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        let clip = self.next.take().or_else(|| self.clips.last().copied());
        self.clips.extend(clip);
        operate(self);
        if clip.is_some() {
            self.clips.pop();
        }
    }

    fn container(&mut self, _id: Option<&Id>, bounds: Rectangle) {
        if bounds.width < SLACK && bounds.height >= GLYPH {
            self.gone.push(bounds);
        }
        self.next = Some(bounds);
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        _bounds: Rectangle,
        content: Rectangle,
        _translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        self.next = Some(content);
    }

    fn text_input(&mut self, _id: Option<&Id>, bounds: Rectangle, _state: &mut dyn TextInput) {
        self.inputs.push(bounds);
    }

    fn text(&mut self, _id: Option<&Id>, bounds: Rectangle, text: &str) {
        let clip = self.clips.last().copied().unwrap_or(Rectangle::INFINITE);
        self.shown.push(Shown {
            text: text.to_owned(),
            bounds,
            clip,
        });
    }
}

fn collect<M>(view: Element<'_, M>, size: Size) -> Collector {
    let mut renderer =
        block_on(iced::Renderer::new(ui_font(), Pixels(16.0), None)).expect("可建立無視窗渲染器");
    let mut ui = UserInterface::build(view, size, Cache::new(), &mut renderer);
    let mut collector = Collector::default();
    ui.operate(&renderer, &mut collector);
    collector
}

fn window(harness: &Harness, size: Size) -> Collector {
    match harness.browser.dialog_view() {
        Some(dialog) => collect(dialog, size),
        None => collect(harness.browser.view(), size),
    }
}

fn measure(
    text: &str,
    width: f32,
    (size, line): (f32, f32),
    font: Font,
    wrapping: Wrapping,
) -> Size {
    Paragraph::with_text(Text {
        content: text,
        bounds: Size::new(width, f32::INFINITY),
        size: Pixels(size),
        line_height: LineHeight::Absolute(Pixels(line)),
        font,
        align_x: iced::advanced::text::Alignment::Default,
        align_y: alignment::Vertical::Top,
        shaping: Shaping::Advanced,
        wrapping,
    })
    .min_bounds()
}

fn is_cut(shown: &Shown) -> bool {
    let Size { width, height } = shown.bounds.size();
    let lines = SIZES.map(|size| (size, size * 1.3));
    let mut cut = false;
    for font in [ui_font(), ui_bold_font(), heading_font(), mono_font()] {
        for metrics in BUTTON_LINES.into_iter().chain(lines) {
            for wrapping in [Wrapping::Word, Wrapping::WordOrGlyph, Wrapping::None] {
                let measured = measure(&shown.text, width, metrics, font, wrapping);
                if (measured.height - height).abs() > 0.6 {
                    continue;
                }
                if measured.width <= width + SLACK {
                    return false;
                }
                cut = true;
            }
        }
    }
    cut
}

fn is_folded_button(Shown { bounds, clip, .. }: &Shown) -> bool {
    let padding = [bounds.y - clip.y, bounds.x - clip.x];
    let below = clip.height - bounds.height - padding[0];
    let matches = |[y, x]: [f32; 2]| {
        (padding[0] - y).abs() < 0.1 && (padding[1] - x).abs() < 0.1 && (below - y).abs() < 0.1
    };
    bounds.height > ONE_LINE && BUTTON_PADDING.into_iter().any(matches)
}

fn sticks_out(shown: &Shown) -> bool {
    let Shown { bounds, clip, .. } = shown;
    bounds.x < clip.x - SLACK
        || bounds.y < clip.y - SLACK
        || bounds.x + bounds.width > clip.x + clip.width + SLACK
        || bounds.y + bounds.height > clip.y + clip.height + SLACK
}

fn fault_of(shown: &Shown) -> Option<Fault> {
    let Size { width, height } = shown.bounds.size();
    if width < SLACK || height < SLACK {
        Some(Fault::Squeezed)
    } else if sticks_out(shown) {
        Some(Fault::Outside)
    } else if is_folded_button(shown) {
        Some(Fault::Folded)
    } else {
        is_cut(shown).then_some(Fault::TooWide)
    }
}

pub(super) fn problems(harness: &Harness, size: Size) -> Vec<Problem> {
    let collector = window(harness, size);
    let texts = collector.shown.into_iter().filter_map(|shown| {
        let fault = fault_of(&shown).filter(|_| !shown.text.trim().is_empty())?;
        Some(Problem {
            fault,
            text: shown.text,
            bounds: shown.bounds,
        })
    });
    let inputs = collector.inputs.into_iter();
    let narrow = inputs
        .filter(|bounds| bounds.width < USABLE_INPUT)
        .map(|bounds| Problem {
            fault: Fault::NarrowInput,
            text: String::new(),
            bounds,
        });
    let gone = collector.gone.into_iter().map(|bounds| Problem {
        fault: Fault::Squeezed,
        text: String::new(),
        bounds,
    });
    texts.chain(narrow).chain(gone).collect()
}
