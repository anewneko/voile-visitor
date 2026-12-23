use std::sync::LazyLock;

use iced::widget::svg::{Handle, Svg};

const LOGO_WIDTH: f32 = 240.0;
const LOGO_MIN_WIDTH: f32 = 160.0;
const LOGO_RATIO: f32 = 26.0 / 137.0;
const PASS_WIDTH: f32 = 40.0;
const PASS_RATIO: f32 = 26.0 / 20.0;

static LOGO_DARK: LazyLock<Handle> =
    LazyLock::new(|| embedded(include_bytes!("../../assets/logo-dark.svg")));
static LOGO_LIGHT: LazyLock<Handle> =
    LazyLock::new(|| embedded(include_bytes!("../../assets/logo-light.svg")));
static PASS: LazyLock<Handle> =
    LazyLock::new(|| embedded(include_bytes!("../../assets/visitor-pass.svg")));

fn embedded(svg: &'static [u8]) -> Handle {
    Handle::from_memory(svg)
}

pub(super) fn logo(dark: bool, available: f32) -> Svg<'static> {
    if available < LOGO_MIN_WIDTH {
        return Svg::new(PASS.clone())
            .width(PASS_WIDTH)
            .height(PASS_WIDTH * PASS_RATIO);
    }
    let handle: &Handle = if dark { &LOGO_DARK } else { &LOGO_LIGHT };
    let width = LOGO_WIDTH.min(available);
    Svg::new(handle.clone())
        .width(width)
        .height(width * LOGO_RATIO)
}
