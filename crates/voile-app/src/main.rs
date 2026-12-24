#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod browser;
mod conflict;
mod editor;
mod i18n;
mod images;
mod render;
mod theme;

fn main() -> iced::Result {
    browser::run(std::env::args_os().skip(1).map(Into::into).collect())
}
