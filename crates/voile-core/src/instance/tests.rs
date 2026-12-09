use std::fs::{self, File};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, SystemTime};

use super::{InstanceLock, hand_over, requests_dir, take_requests, wait_taken};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);
const ANY_AGE: Duration = Duration::MAX;

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let serial = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("voile-instance-{}-{serial}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        Self(path.join("config"))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if let Some(parent) = self.0.parent() {
            let _ = fs::remove_dir_all(parent);
        }
    }
}

fn paths(texts: &[&str]) -> Vec<PathBuf> {
    texts.iter().map(PathBuf::from).collect()
}

#[test]
fn only_the_first_claim_gets_the_lock() {
    let dir = TempDir::new();
    let first = InstanceLock::claim(&dir.0).unwrap();
    assert!(first.is_some());
    assert!(InstanceLock::claim(&dir.0).unwrap().is_none());
    assert_eq!(first.unwrap().requests(), requests_dir(&dir.0));
    assert!(requests_dir(&dir.0).is_dir());
}

#[test]
fn a_lock_file_left_behind_does_not_block_the_next_start() {
    let dir = TempDir::new();
    let first = InstanceLock::claim(&dir.0).unwrap().unwrap();
    drop(first);
    assert!(dir.0.join("instance.lock").exists());
    assert!(InstanceLock::claim(&dir.0).unwrap().is_some());
}

#[test]
fn handed_over_files_are_taken_once_in_order() {
    let dir = TempDir::new();
    let lock = InstanceLock::claim(&dir.0).unwrap().unwrap();
    let first = hand_over(&dir.0, &paths(&["C:\\書庫\\甲.md"])).unwrap();
    let second = hand_over(&dir.0, &paths(&["C:\\書庫\\乙.md", "D:\\丙.md"])).unwrap();
    assert!(first.exists() && second.exists());
    assert_eq!(
        take_requests(lock.requests(), ANY_AGE),
        Some(paths(&["C:\\書庫\\甲.md", "C:\\書庫\\乙.md", "D:\\丙.md"]))
    );
    assert!(!first.exists() && !second.exists());
    assert_eq!(take_requests(lock.requests(), ANY_AGE), None);
}

#[test]
fn a_request_without_files_still_counts() {
    let dir = TempDir::new();
    hand_over(&dir.0, &[]).unwrap();
    assert_eq!(
        take_requests(&requests_dir(&dir.0), ANY_AGE),
        Some(Vec::new())
    );
}

#[test]
fn stale_and_corrupt_requests_are_removed_but_not_used() {
    let dir = TempDir::new();
    let requests = requests_dir(&dir.0);
    let stale = hand_over(&dir.0, &paths(&["C:\\舊.md"])).unwrap();
    let old = SystemTime::now() - Duration::from_secs(3600);
    File::options()
        .write(true)
        .open(&stale)
        .unwrap()
        .set_modified(old)
        .unwrap();
    let corrupt = requests.join("0-1.json");
    fs::write(&corrupt, b"{not json").unwrap();
    assert_eq!(take_requests(&requests, Duration::from_secs(10)), None);
    assert!(!stale.exists() && !corrupt.exists());
}

#[test]
fn files_being_written_are_left_alone() {
    let dir = TempDir::new();
    let requests = requests_dir(&dir.0);
    fs::create_dir_all(&requests).unwrap();
    let partial = requests.join(".1-2.json.3-0.voile-tmp");
    fs::write(&partial, b"[\"C:\\\\x.md\"").unwrap();
    assert_eq!(take_requests(&requests, ANY_AGE), None);
    assert!(partial.exists());
}

#[test]
fn a_missing_request_folder_has_nothing_to_take() {
    let dir = TempDir::new();
    assert_eq!(take_requests(&requests_dir(&dir.0), ANY_AGE), None);
}

#[test]
fn waiting_ends_when_the_request_is_taken() {
    let dir = TempDir::new();
    let request = hand_over(&dir.0, &paths(&["C:\\甲.md"])).unwrap();
    let requests = requests_dir(&dir.0);
    let taker = thread::spawn(move || {
        thread::sleep(Duration::from_millis(100));
        take_requests(&requests, ANY_AGE)
    });
    assert!(wait_taken(&request, Duration::from_secs(10)));
    assert_eq!(taker.join().unwrap(), Some(paths(&["C:\\甲.md"])));
}

#[test]
fn waiting_gives_up_when_nobody_takes_the_request() {
    let dir = TempDir::new();
    let request = hand_over(&dir.0, &[]).unwrap();
    assert!(!wait_taken(&request, Duration::from_millis(80)));
    assert!(request.exists());
}
