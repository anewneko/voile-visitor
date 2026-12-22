use std::fs;
use std::path::PathBuf;

use super::store::TempDir;
use crate::session::{OutlineNode, OutlineTabState, Session};

#[test]
fn the_outline_tab_round_trips_and_old_files_have_none() {
    let dir = TempDir::new();
    let store = dir.store();
    fs::create_dir_all(store.file().parent().unwrap()).unwrap();
    fs::write(store.file(), b"{\"version\": 1, \"tabs\": []}").unwrap();
    let session = store.load().unwrap().unwrap();
    assert_eq!(session.outline, None);
    store.save(&session).unwrap();
    assert!(
        !fs::read_to_string(store.file())
            .unwrap()
            .contains("outline")
    );
    let folder = PathBuf::from("/書庫/notes");
    let with_outline = Session {
        outline: Some(OutlineTabState {
            position: 2,
            active: true,
            folder: folder.clone(),
            collapsed: vec![
                OutlineNode::document(folder.join("a.md")),
                OutlineNode::heading(folder.join("b.md"), "安裝".to_owned()),
            ],
            filter: "下載 api".to_owned(),
            archived: true,
        }),
        ..session
    };
    store.save(&with_outline).unwrap();
    assert_eq!(store.load().unwrap(), Some(with_outline));
}

#[test]
fn a_plain_outline_tab_writes_only_position_and_folder() {
    let state = OutlineTabState {
        position: 0,
        active: false,
        folder: PathBuf::from("/書庫"),
        collapsed: Vec::new(),
        filter: String::new(),
        archived: false,
    };
    let text = serde_json::to_string(&state).unwrap();
    assert_eq!(text, "{\"position\":0,\"folder\":\"/書庫\"}");
    let node = serde_json::to_string(&OutlineNode::document(PathBuf::from("/a.md"))).unwrap();
    assert_eq!(node, "{\"path\":\"/a.md\"}");
}
