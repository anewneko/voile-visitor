use std::fs;

use super::store::TempDir;
use crate::session::{Session, SidebarState};

#[test]
fn the_sidebar_state_is_written_only_when_it_differs_from_the_default() {
    let dir = TempDir::new();
    let store = dir.store();
    fs::create_dir_all(store.file().parent().unwrap()).unwrap();
    fs::write(store.file(), b"{\"version\": 1, \"tabs\": []}").unwrap();
    let session = store.load().unwrap().unwrap();
    assert!(session.sidebar.is_default());
    store.save(&session).unwrap();
    assert!(
        !fs::read_to_string(store.file())
            .unwrap()
            .contains("sidebar")
    );
    let hidden = Session {
        sidebar: SidebarState {
            hidden: true,
            ..SidebarState::default()
        },
        ..session
    };
    store.save(&hidden).unwrap();
    let text = fs::read_to_string(store.file()).unwrap();
    assert!(text.contains("\"hidden\": true"), "{text}");
    assert!(!text.contains("expanded"), "{text}");
    assert!(!text.contains("created"), "{text}");
    assert_eq!(store.load().unwrap(), Some(hidden));
}

#[test]
fn the_zoom_is_written_only_when_it_is_not_the_default() {
    let dir = TempDir::new();
    let store = dir.store();
    fs::create_dir_all(store.file().parent().unwrap()).unwrap();
    fs::write(store.file(), b"{\"version\": 1, \"tabs\": []}").unwrap();
    let session = store.load().unwrap().unwrap();
    assert_eq!(session.zoom, None);
    store.save(&session).unwrap();
    assert!(!fs::read_to_string(store.file()).unwrap().contains("zoom"));
    let zoomed = Session {
        zoom: Some(150),
        ..session
    };
    store.save(&zoomed).unwrap();
    let text = fs::read_to_string(store.file()).unwrap();
    assert!(text.contains("\"zoom\": 150"), "{text}");
    assert_eq!(store.load().unwrap(), Some(zoomed));
}
