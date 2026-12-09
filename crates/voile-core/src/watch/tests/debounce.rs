use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::watch::debounce::Debouncer;

const DELAY: Duration = Duration::from_millis(200);
const MAX: Duration = Duration::from_secs(1);

fn ms(value: u64) -> Duration {
    Duration::from_millis(value)
}

#[test]
fn nothing_is_due_without_events() {
    let mut debouncer = Debouncer::new(DELAY, MAX);
    assert_eq!(debouncer.deadline(), None);
    assert_eq!(debouncer.take_due(Instant::now()), None);
}

#[test]
fn a_burst_of_events_is_reported_once_after_the_quiet_period() {
    let start = Instant::now();
    let mut debouncer = Debouncer::new(DELAY, MAX);
    debouncer.push(PathBuf::from("a.md"), start);
    debouncer.push(PathBuf::from("a.md"), start + ms(50));
    debouncer.push(PathBuf::from("b.md"), start + ms(100));
    assert_eq!(debouncer.deadline(), Some(start + ms(300)));
    assert_eq!(debouncer.take_due(start + ms(299)), None);
    assert_eq!(
        debouncer.take_due(start + ms(300)),
        Some(vec![PathBuf::from("a.md"), PathBuf::from("b.md")])
    );
    assert_eq!(debouncer.deadline(), None);
    assert_eq!(debouncer.take_due(start + ms(400)), None);
}

#[test]
fn continuous_events_are_reported_no_later_than_the_maximum_wait() {
    let start = Instant::now();
    let mut debouncer = Debouncer::new(DELAY, MAX);
    for step in 0..20 {
        debouncer.push(PathBuf::from("a.md"), start + ms(step * 100));
    }
    assert_eq!(debouncer.deadline(), Some(start + MAX));
    assert!(debouncer.take_due(start + MAX).is_some());
    debouncer.push(PathBuf::from("a.md"), start + ms(2000));
    assert_eq!(debouncer.deadline(), Some(start + ms(2200)));
}

#[cfg(windows)]
#[test]
fn paths_differing_only_in_case_are_reported_once_on_windows() {
    let start = Instant::now();
    let mut debouncer = Debouncer::new(DELAY, MAX);
    debouncer.push(PathBuf::from(r"C:\Notes\A.md"), start);
    debouncer.push(PathBuf::from(r"c:\notes\a.md"), start);
    assert_eq!(
        debouncer.take_due(start + DELAY).map(|paths| paths.len()),
        Some(1)
    );
}
