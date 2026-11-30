use std::path::{Path, PathBuf};

use iced::widget::Id;
use iced::widget::text_editor::{Action, Edit};
use iced_test::core::{Event, input_method};
use iced_test::simulator;

use crate::{App, EDITOR_ID, Message, blocks, sample};

fn index_app() -> App {
    App::with_document(
        PathBuf::from("index.md"),
        sample::INDEX.to_owned(),
        sample::INDEX.to_owned(),
    )
}

fn block_starting_with(app: &App, prefix: &str) -> usize {
    blocks::split(app.source())
        .iter()
        .position(|range| app.source()[range.clone()].starts_with(prefix))
        .expect("範例中有此區塊")
}

fn apply(app: &mut App, messages: impl IntoIterator<Item = Message>) {
    for message in messages {
        let _ = app.update(message);
    }
}

#[test]
fn clicking_block_opens_editor_and_done_restores_identical_source() {
    let mut app = index_app();
    let target = block_starting_with(&app, "這是");

    let mut ui = simulator(app.view());
    ui.click(Id::from(format!("block-{target}")))
        .expect("區塊可點擊");
    let messages: Vec<Message> = ui.into_messages().collect();
    assert!(matches!(messages.as_slice(), [Message::Edit(index)] if *index == target));
    apply(&mut app, messages);

    let mut ui = simulator(app.view());
    assert!(ui.find(Id::from(EDITOR_ID)).is_ok(), "區塊換成 text_editor");
    ui.click("完成（Esc）").expect("有完成按鈕");
    let messages: Vec<Message> = ui.into_messages().collect();
    apply(&mut app, messages);

    let mut ui = simulator(app.view());
    assert!(ui.find(Id::from(EDITOR_ID)).is_err(), "回到渲染");
    drop(ui);
    assert_eq!(app.source().as_bytes(), sample::INDEX.as_bytes());
}

#[test]
fn ime_commit_and_typing_only_change_the_edited_block() {
    let mut app = index_app();
    let target = block_starting_with(&app, "這是");
    let range = blocks::split(app.source())[target].clone();
    apply(&mut app, [Message::Edit(target)]);

    let mut ui = simulator(app.view());
    ui.click(Id::from(EDITOR_ID)).expect("可聚焦編輯器");
    let _ = ui.simulate([
        Event::InputMethod(input_method::Event::Opened),
        Event::InputMethod(input_method::Event::Preedit(
            "ㄓㄨㄥ".to_owned(),
            Some(0.."ㄓㄨㄥ".len()),
        )),
        Event::InputMethod(input_method::Event::Preedit(String::new(), None)),
        Event::InputMethod(input_method::Event::Commit("中文".to_owned())),
    ]);
    let _ = ui.typewrite("ab");
    let messages: Vec<Message> = ui.into_messages().collect();
    assert!(messages.iter().any(|message| matches!(
        message,
        Message::EditorAction(Action::Edit(Edit::Paste(text))) if text.as_str() == "中文"
    )));
    apply(&mut app, messages);
    apply(&mut app, [Message::Commit]);

    let source = app.source();
    assert_eq!(&source[..range.start], &sample::INDEX[..range.start]);
    assert!(source.ends_with(&sample::INDEX[range.end..]));
    let edited_end = source.len() - (sample::INDEX.len() - range.end);
    let edited = &source[range.start..edited_end];
    assert_eq!(edited.replacen("中文ab", "", 1), &sample::INDEX[range]);
}

fn sample_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("voile-wp0-test-{name}-{}", std::process::id()));
    sample::prepare_in(&dir).expect("可寫入暫存目錄");
    dir
}

fn open(path: &Path) -> App {
    let source = std::fs::read_to_string(path).expect("範例檔存在");
    App::with_document(path.to_path_buf(), source.clone(), source)
}

#[test]
fn links_open_documents_and_history_goes_back_with_edits_kept() {
    let dir = sample_dir("nav");
    let index = dir.join("index.md");
    let mut app = open(&index);
    let target = block_starting_with(&app, "這是");
    let mut edit = vec![Message::Edit(target)];
    edit.extend(
        "新增"
            .chars()
            .map(|ch| Message::EditorAction(Action::Edit(Edit::Insert(ch)))),
    );
    edit.push(Message::Commit);
    apply(&mut app, edit);
    let edited = app.source().to_owned();

    apply(&mut app, [Message::Link("./other.md".to_owned())]);
    assert_eq!(app.path(), dir.join("other.md"));
    apply(&mut app, [Message::Link("./sub/deep.md".to_owned())]);
    assert_eq!(app.path(), dir.join("sub").join("deep.md"));
    apply(&mut app, [Message::Link("../index.md".to_owned())]);
    assert_eq!(app.path(), index);
    assert_eq!(app.source(), edited);

    let mut ui = simulator(app.view());
    ui.click("← 上一頁").expect("有上一頁按鈕");
    let messages: Vec<Message> = ui.into_messages().collect();
    apply(&mut app, messages);
    assert_eq!(app.path(), dir.join("sub").join("deep.md"));
    apply(&mut app, [Message::Back, Message::Back]);
    assert_eq!(app.path(), index);
    assert_eq!(app.source(), edited);
    apply(&mut app, [Message::Forward]);
    assert_eq!(app.path(), dir.join("other.md"));

    apply(&mut app, [Message::Link("missing.md".to_owned())]);
    assert_eq!(app.path(), dir.join("other.md"));
    assert!(app.status().starts_with("找不到"));

    let _ = std::fs::remove_dir_all(dir);
}
