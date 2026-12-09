use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use iced_test::futures::futures::StreamExt;
use iced_test::futures::futures::executor::block_on;
use voile_core::instance::{InstanceLock, hand_over, requests_dir, take_requests};

use super::harness::{Files, Harness};
use crate::browser::Message;
use crate::browser::instance::{Launch, hand_over_or_take, watch_requests};

#[test]
fn handed_over_files_open_new_tabs_or_switch_to_open_ones() {
    let files = Files::new();
    let a = files.write("a.md", "# 甲\n");
    let b = files.write("b.md", "# 乙\n");
    let c = files.write("c.md", "# 丙\n");
    let mut harness = Harness::new(&[a.clone(), b.clone()]);
    assert_eq!(harness.active_path(), a);

    harness.send(Message::HandedOver(vec![c.clone(), c.clone()]));
    assert_eq!(harness.tab_paths(), [a.clone(), b.clone(), c.clone()]);
    assert_eq!(harness.active_path(), c);

    let b_again = if cfg!(windows) {
        PathBuf::from(b.to_string_lossy().to_uppercase())
    } else {
        b.clone()
    };
    harness.send(Message::HandedOver(vec![b_again]));
    assert_eq!(harness.tab_paths(), [a.clone(), b.clone(), c.clone()]);
    assert_eq!(harness.active_path(), b);

    harness.send(Message::HandedOver(Vec::new()));
    assert_eq!(harness.tab_paths(), [a, b.clone(), c]);
    assert_eq!(harness.active_path(), b);
}

#[test]
fn handed_over_files_open_in_an_empty_window() {
    let files = Files::new();
    let a = files.write("a.md", "# 甲\n");
    let mut harness = Harness::new(&[]);
    harness.send(Message::HandedOver(vec![a.clone()]));
    assert_eq!(harness.tab_paths(), std::slice::from_ref(&a));
    assert_eq!(harness.active_path(), a);
}

#[test]
fn the_running_window_hears_requests_through_the_exchange_folder() {
    let files = Files::new();
    let config = files.path("config");
    let lock = InstanceLock::claim(&config).unwrap().unwrap();
    let early = hand_over(&config, &[PathBuf::from("C:\\早.md")]).unwrap();
    let (sender, receiver) = mpsc::channel();
    let dir = lock.requests().to_path_buf();
    thread::spawn(move || {
        let mut stream = Box::pin(watch_requests(&dir));
        while let Some(paths) = block_on(stream.next()) {
            if sender.send(paths).is_err() {
                return;
            }
        }
    });
    let wait = Duration::from_secs(10);
    assert_eq!(
        receiver.recv_timeout(wait).unwrap(),
        [PathBuf::from("C:\\早.md")]
    );
    assert!(!early.exists());
    let later = hand_over(&config, &[PathBuf::from("C:\\晚.md")]).unwrap();
    assert_eq!(
        receiver.recv_timeout(wait).unwrap(),
        [PathBuf::from("C:\\晚.md")]
    );
    assert!(!later.exists());
}

#[test]
fn a_second_start_hands_over_and_steps_aside() {
    let files = Files::new();
    let config = files.path("config");
    let lock = InstanceLock::claim(&config).unwrap().unwrap();
    let requests = lock.requests().to_path_buf();
    let taker = thread::spawn(move || {
        for _ in 0..200 {
            if let Some(paths) = take_requests(&requests, Duration::MAX) {
                return paths;
            }
            thread::sleep(Duration::from_millis(10));
        }
        Vec::new()
    });
    let target = files.path("甲.md");
    let launch = hand_over_or_take(&config, std::slice::from_ref(&target));
    assert!(matches!(launch, Launch::HandedOver));
    assert_eq!(taker.join().unwrap(), [target]);
    drop(lock);
}

#[test]
fn a_second_start_takes_over_when_the_first_one_goes_away_without_answering() {
    let files = Files::new();
    let config = files.path("config");
    let lock = InstanceLock::claim(&config).unwrap().unwrap();
    let closer = thread::spawn(move || {
        thread::sleep(Duration::from_millis(100));
        drop(lock);
    });
    let launch = hand_over_or_take(&config, &[files.path("甲.md")]);
    closer.join().unwrap();
    assert!(matches!(launch, Launch::Window(Some(_))));
    assert_eq!(take_requests(&requests_dir(&config), Duration::MAX), None);
}
