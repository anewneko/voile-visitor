use std::fs;

use crate::draft::ContentHash;
use crate::watch::{Observation, Reaction, WatchError, observe};

#[test]
fn an_observation_is_judged_by_the_state_at_that_moment() {
    let path = std::env::temp_dir().join(format!("voile-observe-{}.md", std::process::id()));
    fs::write(&path, "新\n").unwrap();
    let (old, new) = (ContentHash::of("舊\n"), ContentHash::of("新\n"));
    let seen = observe(&path).unwrap();
    assert_eq!(seen, Observation::saved("新\n", new));
    let react = |base, unsaved| seen.react(&path, base, unsaved).unwrap();
    assert_eq!(react(new, true), Reaction::Ignore);
    assert_eq!(react(old, true), Reaction::Conflict);
    assert_eq!(react(old, false), Reaction::Reload("新\n".to_owned()));

    fs::write(&path, [0xff, 0xfe]).unwrap();
    let garbled = observe(&path).unwrap();
    assert!(matches!(
        garbled.react(&path, old, false),
        Err(WatchError::InvalidUtf8 { .. })
    ));
    assert_eq!(garbled.react(&path, old, true).unwrap(), Reaction::Conflict);

    fs::remove_file(&path).unwrap();
    assert_eq!(observe(&path).unwrap(), Observation::Missing);
}
