#[cfg(test)]
mod tests;

use std::fmt;

use iced::widget::{column, container, pick_list, row, rule, text, text_editor, text_input};
use iced::{Element, Fill, Font, font};

pub const SAMPLE: &str = "繁體中文：臺灣、圖書館、龜鬱齉、說話、門口、骨頭、直角、經過、遍歷\n\
標點：，。、；：？！「」『』（）《》——……　全形空白在引號內「　」\n\
日文假名：ヴワル魔法図書館　English: The quick brown fox jumps 0123456789\n\
Emoji 與罕用字：📚✨　𠀀𪚥（後兩字可能缺字，屬正常）";

pub const EDITOR_SEED: &str = "在這裡用注音輸入：\n\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontChoice {
    pub label: &'static str,
    pub font: Font,
}

impl fmt::Display for FontChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label)
    }
}

pub const FONTS: [FontChoice; 6] = [
    FontChoice {
        label: "Microsoft JhengHei（微軟正黑體）",
        font: Font::with_name("Microsoft JhengHei"),
    },
    FontChoice {
        label: "Microsoft JhengHei UI",
        font: Font::with_name("Microsoft JhengHei UI"),
    },
    FontChoice {
        label: "PMingLiU（新細明體）",
        font: Font::with_name("PMingLiU"),
    },
    FontChoice {
        label: "Noto Sans TC（若有安裝）",
        font: Font::with_name("Noto Sans TC"),
    },
    FontChoice {
        label: "預設 SansSerif（交給系統後備）",
        font: Font::DEFAULT,
    },
    FontChoice {
        label: "Monospace（程式碼區塊用）",
        font: Font::MONOSPACE,
    },
];

const SIZES: [u16; 5] = [12, 14, 16, 20, 28];

pub fn main() -> iced::Result {
    iced::application(Lab::default, Lab::update, Lab::view)
        .title("WP0 字型與注音輸入測試")
        .default_font(FONTS[0].font)
        .window_size((1000.0, 860.0))
        .run()
}

pub struct Lab {
    font: FontChoice,
    size: u16,
    editor: text_editor::Content,
    input: String,
}

impl Default for Lab {
    fn default() -> Self {
        let mut editor = text_editor::Content::with_text(EDITOR_SEED);
        editor.perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
        Self {
            font: FONTS[0],
            size: 16,
            editor,
            input: String::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    FontSelected(FontChoice),
    SizeSelected(u16),
    EditorAction(text_editor::Action),
    InputChanged(String),
}

impl Lab {
    pub fn update(&mut self, message: Message) {
        match message {
            Message::FontSelected(font) => self.font = font,
            Message::SizeSelected(size) => self.size = size,
            Message::EditorAction(action) => self.editor.perform(action),
            Message::InputChanged(input) => self.input = input,
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        let font = self.font.font;
        let bold = Font {
            weight: font::Weight::Bold,
            ..font
        };
        let size = f32::from(self.size);
        let cursor = self.editor.cursor().position;
        let controls = row![
            text("字型"),
            pick_list(FONTS, Some(self.font), Message::FontSelected),
            text("大小"),
            pick_list(SIZES, Some(self.size), Message::SizeSelected),
        ]
        .spacing(8)
        .align_y(iced::Center);
        let samples = column![
            text(SAMPLE).font(font).size(size),
            text("粗體：繁體中文粗體顯示測試 Bold 0123")
                .font(bold)
                .size(size),
        ]
        .spacing(6);
        column![
            controls,
            text("① 字型顯示").size(18),
            container(samples).padding(8).width(Fill),
            rule::horizontal(1),
            text("② 注音輸入（text_editor）：切到注音打字、選字，觀察組字底線與選字框位置")
                .size(18),
            text_editor(&self.editor)
                .id("ime-editor")
                .font(font)
                .size(size)
                .height(220)
                .on_action(Message::EditorAction),
            text(format!(
                "游標：第 {} 行、行內 UTF-8 位元組偏移 {}・全文 {} 個字元",
                cursor.line + 1,
                cursor.column,
                self.editor.text().chars().count()
            ))
            .size(13),
            rule::horizontal(1),
            text("③ 對照：text_input（單行）").size(18),
            text_input("在這裡也試試注音", &self.input)
                .id("ime-input")
                .font(font)
                .size(size)
                .on_input(Message::InputChanged),
        ]
        .spacing(10)
        .padding(16)
        .into()
    }
}
