#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod browser;
mod conflict;
mod editor;
mod images;
mod render;
mod theme;

fn main() -> iced::Result {
    #[cfg(feature = "inline-spike")]
    if std::env::var_os("VOILE_INLINE_SPIKE").is_some() {
        return editor::inline_spike();
    }
    browser::run(std::env::args_os().skip(1).map(Into::into).collect())
}
