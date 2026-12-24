use iced::widget::{Column, Row, column, container, row, text};
use iced::{Element, FillPortion};

use crate::browser::Message;
use crate::browser::view::faded_text;
use crate::i18n::shortcuts as words;
use crate::render::ui_bold_font;
use crate::theme;

pub(super) struct Group {
    pub(super) title: words::Group,
    pub(super) shortcuts: &'static [Shortcut],
}

pub(super) struct Shortcut {
    pub(super) action: words::Action,
    pub(super) keys: &'static [&'static [words::Key]],
}

const fn group(title: words::Group, shortcuts: &'static [Shortcut]) -> Group {
    Group { title, shortcuts }
}

const fn key(action: words::Action, keys: &'static [&'static [words::Key]]) -> Shortcut {
    Shortcut { action, keys }
}

const fn plain(keys: &'static str) -> words::Key {
    words::Key::Plain { keys }
}

pub(super) const KEYS: &[Group] = &[
    group(
        words::Group::Files,
        &[
            key(words::Action::Open, &[&[plain("Ctrl+O")]]),
            key(words::Action::Create, &[&[plain("Ctrl+N")]]),
            key(words::Action::Save, &[&[plain("Ctrl+S")]]),
            key(words::Action::NewTab, &[&[plain("Ctrl+T")]]),
            key(words::Action::CloseTab, &[&[plain("Ctrl+W")]]),
            key(
                words::Action::CycleTab,
                &[&[plain("Ctrl+Tab")], &[plain("Ctrl+Shift+Tab")]],
            ),
            key(words::Action::Split, &[&[plain("Ctrl+\\")]]),
            key(words::Action::SwitchHalf, &[&[plain("F6")]]),
            key(words::Action::OpenInBackground, &[&[words::Key::ClickLink]]),
        ],
    ),
    group(
        words::Group::Browsing,
        &[
            key(
                words::Action::History,
                &[
                    &[plain("Alt+←"), words::Key::BrowserBack],
                    &[plain("Alt+→"), words::Key::BrowserForward],
                ],
            ),
            key(words::Action::Reload, &[&[plain("F5"), plain("Ctrl+R")]]),
            key(words::Action::Address, &[&[plain("Ctrl+L")]]),
            key(
                words::Action::Complete,
                &[&[plain("Tab"), plain("Shift+Tab")]],
            ),
            key(words::Action::Find, &[&[plain("Ctrl+F")]]),
            key(
                words::Action::FindNext,
                &[
                    &[plain("Enter"), plain("F3")],
                    &[plain("Shift+Enter"), plain("Shift+F3")],
                ],
            ),
            key(words::Action::SelectPage, &[&[plain("Ctrl+A")]]),
            key(words::Action::CopySelection, &[&[plain("Ctrl+C")]]),
            key(words::Action::ToggleBookmark, &[&[plain("Ctrl+D")]]),
            key(words::Action::Bookmarks, &[&[plain("Ctrl+Shift+O")]]),
            key(words::Action::Visits, &[&[plain("Ctrl+H")]]),
            key(
                words::Action::Zoom,
                &[
                    &[words::Key::ZoomIn, words::Key::ZoomInPlus],
                    &[words::Key::ZoomOut],
                    &[plain("Ctrl+0")],
                ],
            ),
            key(words::Action::ZoomWithWheel, &[&[words::Key::Wheel]]),
        ],
    ),
    group(
        words::Group::Editing,
        &[
            key(words::Action::ToggleLock, &[&[plain("Ctrl+E")]]),
            key(words::Action::LeaveEditor, &[&[plain("Esc")]]),
            key(
                words::Action::Undo,
                &[
                    &[plain("Ctrl+Z")],
                    &[plain("Ctrl+Y"), plain("Ctrl+Shift+Z")],
                ],
            ),
            key(words::Action::TogglePrivate, &[&[plain("Ctrl+Shift+P")]]),
            key(words::Action::MoveBlocks, &[&[plain("Ctrl+Shift+M")]]),
        ],
    ),
    group(
        words::Group::InEditor,
        &[
            key(
                words::Action::Emphasis,
                &[&[plain("Ctrl+B")], &[plain("Ctrl+I")]],
            ),
            key(
                words::Action::Indent,
                &[&[plain("Tab")], &[plain("Shift+Tab")]],
            ),
            key(
                words::Action::MoveByWord,
                &[&[plain("Ctrl+←"), plain("Ctrl+→")]],
            ),
            key(
                words::Action::DeleteWord,
                &[&[plain("Ctrl+Backspace")], &[plain("Ctrl+Delete")]],
            ),
            key(
                words::Action::Ends,
                &[
                    &[plain("Home"), plain("Ctrl+Home")],
                    &[plain("End"), plain("Ctrl+End")],
                ],
            ),
            key(words::Action::SelectAll, &[&[plain("Ctrl+A")]]),
            key(
                words::Action::Clipboard,
                &[&[plain("Ctrl+X")], &[plain("Ctrl+C")], &[plain("Ctrl+V")]],
            ),
        ],
    ),
    group(
        words::Group::Libraries,
        &[
            key(words::Action::Library, &[&[plain("Ctrl+Shift+L")]]),
            key(words::Action::ToggleTree, &[&[plain("Ctrl+B")]]),
            key(words::Action::Relocate, &[&[plain("F2")]]),
            key(words::Action::RenameItem, &[&[plain("F2")]]),
            key(words::Action::DeleteItem, &[&[plain("Delete")]]),
        ],
    ),
    group(
        words::Group::Menus,
        &[
            key(words::Action::MoreMenu, &[&[plain("F10")]]),
            key(
                words::Action::ContextMenu,
                &[&[words::Key::Menu, plain("Shift+F10")]],
            ),
            key(
                words::Action::ChooseInMenu,
                &[&[
                    plain("↑"),
                    plain("↓"),
                    plain("Home"),
                    plain("End"),
                    plain("Enter"),
                    words::Key::Space,
                ]],
            ),
            key(words::Action::CloseOverlay, &[&[plain("Esc")]]),
            key(words::Action::Settings, &[&[plain("Ctrl+,")]]),
            key(words::Action::About, &[&[plain("F1")]]),
        ],
    ),
];

const NAME_PORTION: u16 = 2;
const KEYS_PORTION: u16 = 3;

fn keycap(label: words::Key) -> Element<'static, Message> {
    container(text(label).size(12))
        .padding([2, 7])
        .style(theme::style::keycap)
        .into()
}

fn line(shortcut: &Shortcut) -> Element<'static, Message> {
    let mut caps = Vec::new();
    for (index, alternatives) in shortcut.keys.iter().enumerate() {
        if index > 0 {
            caps.push(
                container(text(words::List::Or).size(12).style(faded_text))
                    .padding([2, 0])
                    .into(),
            );
        }
        caps.extend(alternatives.iter().map(|label| keycap(label.clone())));
    }
    row![
        container(text(shortcut.action.clone()).size(13))
            .padding([3, 0])
            .width(FillPortion(NAME_PORTION)),
        Row::with_children(caps)
            .spacing(6)
            .width(FillPortion(KEYS_PORTION))
            .wrap()
            .vertical_spacing(6),
    ]
    .spacing(16)
    .into()
}

fn section(group: &Group) -> Element<'static, Message> {
    column![
        text(group.title.clone()).size(14).font(ui_bold_font()),
        Column::with_children(group.shortcuts.iter().map(line)).spacing(6),
    ]
    .spacing(10)
    .into()
}

pub(super) fn keys() -> Element<'static, Message> {
    column![
        text(words::List::Note).size(13).style(faded_text),
        Column::with_children(KEYS.iter().map(section)).spacing(22),
    ]
    .spacing(16)
    .into()
}
