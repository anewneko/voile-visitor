use std::path::Path;

use iced::widget::text::Wrapping;
use iced::widget::{
    Column, checkbox, column, container, mouse_area, row, scrollable, space, text, text_input,
    tooltip,
};
use iced::{Center, Element, Fill, padding};
use voile_core::library::{OutlineDocument, OutlineMatch, filter_outline};
use voile_core::session::OutlineNode;

use super::{Listing, OutlineMessage, OutlinePage, input_id, outlined};
use crate::browser::view::{faded_text, hint};
use crate::browser::{Browser, Message};
use crate::render;
use crate::theme::{self, Icon, IconShape, Kind, Shape};

const ROW_LIMIT: usize = 3000;
const INDENT: f32 = 18.0;
const CARET_WIDTH: f32 = 20.0;
const EMPTY: &str = "這個資料夾裡沒有 Markdown 文件。";

impl Browser {
    pub(in crate::browser) fn outline_view(page: &OutlinePage) -> Element<'_, Message> {
        let filtering = !page.filter.trim().is_empty();
        let ready = matches!(page.listing, Listing::Ready(_));
        let action = |label, message| {
            theme::button(label, Shape::Small, Kind::Secondary)
                .on_press_maybe((ready && !filtering).then_some(outlined(message)))
        };
        let filter = text_input("篩選：標題或文件名稱…", &page.filter)
            .id(input_id())
            .on_input(|text| outlined(OutlineMessage::Filter(text)))
            .padding(6)
            .style(theme::style::input);
        let archived = checkbox(page.include_archived)
            .label("包含已歸檔")
            .on_toggle(|include| outlined(OutlineMessage::IncludeArchived(include)))
            .text_size(13);
        let mut body = column![
            row![
                text(page.folder.display().to_string())
                    .size(13)
                    .style(faded_text),
                space::horizontal(),
                action("全部展開", OutlineMessage::ExpandAll),
                action("全部收合", OutlineMessage::CollapseAll),
            ]
            .spacing(6)
            .align_y(Center),
            row![theme::focus_ring(filter), archived]
                .spacing(12)
                .align_y(Center),
        ]
        .spacing(12)
        .max_width(860);
        body = body.push(match &page.listing {
            Listing::Loading => text("讀取索引中…").size(15).into(),
            Listing::Failed(reason) => text(format!("無法列出大綱：{reason}"))
                .size(15)
                .style(text::danger)
                .into(),
            Listing::Ready(documents) => outline_list(page, documents),
        });
        scrollable(container(body).padding(24).center_x(Fill))
            .height(Fill)
            .into()
    }
}

fn outline_list<'a>(
    page: &'a OutlinePage,
    documents: &'a [OutlineDocument],
) -> Element<'a, Message> {
    let total = documents
        .iter()
        .filter(|document| page.include_archived || !document.archived)
        .count();
    if documents.is_empty() {
        return text(EMPTY).size(15).into();
    }
    let matches = filter_outline(documents, &page.filter, page.include_archived);
    let mut list = Column::new().spacing(2);
    let mut rows = 0;
    for found in &matches {
        if rows >= ROW_LIMIT {
            list = list.push(
                text(format!(
                    "項目太多，只列出前 {ROW_LIMIT} 項；請用篩選縮小範圍。"
                ))
                .size(13)
                .style(faded_text),
            );
            break;
        }
        let document = &documents[found.document];
        rows += 1;
        list = list.push(document_row(page, document));
        if page.is_collapsed(&OutlineNode::document(document.path.clone())) {
            continue;
        }
        for &index in &found.headings {
            if !is_hidden(page, document, index) {
                rows += 1;
                list = list.push(heading_row(page, document, index));
            }
        }
    }
    column![count_line(page, documents, &matches, total), list]
        .spacing(10)
        .into()
}

fn count_line(
    page: &OutlinePage,
    documents: &[OutlineDocument],
    matches: &[OutlineMatch],
    total: usize,
) -> Element<'static, Message> {
    let archived = documents
        .iter()
        .filter(|document| document.archived)
        .count();
    let mut line = if page.filter.trim().is_empty() {
        format!("共 {total} 份文件")
    } else if matches.is_empty() {
        format!(
            "沒有符合「{}」的標題或文件（共 {total} 份文件）",
            page.filter.trim()
        )
    } else {
        format!("符合 {} 份文件（共 {total} 份）", matches.len())
    };
    if !page.include_archived && archived > 0 {
        line = format!("{line}，另有 {archived} 份已歸檔");
    }
    text(line).size(13).style(faded_text).into()
}

fn is_hidden(page: &OutlinePage, document: &OutlineDocument, index: usize) -> bool {
    document.ancestors(index).any(|ancestor| {
        page.is_collapsed(&OutlineNode::heading(
            document.path.clone(),
            document.headings[ancestor].anchor.clone(),
        ))
    })
}

fn document_row<'a>(page: &OutlinePage, document: &'a OutlineDocument) -> Element<'a, Message> {
    let node = OutlineNode::document(document.path.clone());
    let caret = caret(page, node, !document.headings.is_empty());
    let mut label = row![
        theme::label(document.display_title(), Shape::Menu)
            .font(render::ui_bold_font())
            .wrapping(Wrapping::WordOrGlyph)
    ]
    .spacing(10)
    .align_y(Center);
    if let Some(place) = subfolder(&page.folder, &document.path) {
        label = label.push(text(place).size(12).style(faded_text));
    }
    if document.archived {
        label = label.push(text("已歸檔").size(12).style(faded_text));
    }
    let open = entry(label.into(), &document.path, None);
    row![caret, open].align_y(Center).into()
}

fn heading_row<'a>(
    page: &OutlinePage,
    document: &'a OutlineDocument,
    index: usize,
) -> Element<'a, Message> {
    let heading = &document.headings[index];
    let depth = document.ancestors(index).count() + 1;
    let node = OutlineNode::heading(document.path.clone(), heading.anchor.clone());
    let caret = caret(page, node, document.has_children(index));
    let label = theme::label(&heading.text, Shape::Menu).wrapping(Wrapping::WordOrGlyph);
    let open = entry(label.into(), &document.path, Some(&heading.anchor));
    #[expect(clippy::cast_precision_loss, reason = "標題最多六層，縮排深度很小")]
    let indent = depth as f32 * INDENT;
    row![caret, open]
        .align_y(Center)
        .padding(padding::left(indent))
        .into()
}

fn caret<'a>(page: &OutlinePage, node: OutlineNode, expandable: bool) -> Element<'a, Message> {
    let slot = space().width(CARET_WIDTH);
    if !expandable || !page.filter.trim().is_empty() {
        return slot.into();
    }
    let (icon, tip) = if page.is_collapsed(&node) {
        (Icon::ChevronRight, "展開")
    } else {
        (Icon::ChevronDown, "收合")
    };
    let toggle = theme::icon_button(icon, IconShape::Mini, Kind::Icon)
        .on_press(outlined(OutlineMessage::Toggle(node)));
    tooltip(toggle, hint(tip), tooltip::Position::Bottom).into()
}

fn entry<'a>(
    label: Element<'a, Message>,
    path: &Path,
    anchor: Option<&String>,
) -> Element<'a, Message> {
    let pick = |background| {
        outlined(OutlineMessage::Pick {
            path: path.to_path_buf(),
            anchor: anchor.cloned(),
            background,
        })
    };
    let item = theme::shaped(label, Shape::Menu, Kind::Text)
        .on_press(pick(false))
        .width(Fill);
    mouse_area(item).on_middle_press(pick(true)).into()
}

fn subfolder(folder: &Path, document: &Path) -> Option<String> {
    let parent = document.parent()?.strip_prefix(folder).ok()?;
    let parts: Vec<String> = parent
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect();
    (!parts.is_empty()).then(|| parts.join("/"))
}
