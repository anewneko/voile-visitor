#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod render;

fn main() -> iced::Result {
    render::showcase::run()
}
