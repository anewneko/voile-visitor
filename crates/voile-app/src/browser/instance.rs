use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use iced::futures::channel::mpsc;
use iced::futures::{Stream, StreamExt};
use iced::{Subscription, Task, window};
use voile_core::draft::config_dir;
use voile_core::instance::{InstanceLock, hand_over, take_requests, wait_taken};
use voile_core::watch::{Depth, Watcher};

use super::tabs::absolute_path;
use super::{APP_NAME, Browser, Message};
use crate::i18n::window::Handover;

const ANSWER_TIMEOUT: Duration = Duration::from_secs(2);
const CLOSING_TIMEOUT: Duration = Duration::from_secs(10);
const RETRY_INTERVAL: Duration = Duration::from_millis(100);
const REQUEST_DELAY: Duration = Duration::from_millis(50);
const STALE_AFTER: Duration = Duration::from_secs(10);

pub(super) enum Launch {
    Window(Option<InstanceLock>),
    HandedOver,
}

pub(super) fn launch(paths: &[PathBuf]) -> Launch {
    let Some(dir) = config_dir() else {
        return Launch::Window(None);
    };
    match InstanceLock::claim(&dir) {
        Ok(Some(lock)) => Launch::Window(Some(lock)),
        Ok(None) => hand_over_or_take(&dir, paths),
        Err(_) => Launch::Window(None),
    }
}

pub(super) fn hand_over_or_take(dir: &Path, paths: &[PathBuf]) -> Launch {
    let absolute: Vec<PathBuf> = paths.iter().map(|path| absolute_path(path)).collect();
    let request = match hand_over(dir, &absolute) {
        Ok(request) => request,
        Err(error) => {
            warn(&Handover::Failed {
                error: error.into(),
            });
            return Launch::HandedOver;
        }
    };
    platform::allow_foreground();
    if wait_taken(&request, ANSWER_TIMEOUT) {
        return Launch::HandedOver;
    }
    let start = Instant::now();
    while start.elapsed() < CLOSING_TIMEOUT {
        if let Ok(Some(lock)) = InstanceLock::claim(dir) {
            let _ = fs::remove_file(&request);
            return Launch::Window(Some(lock));
        }
        if wait_taken(&request, RETRY_INTERVAL) {
            return Launch::HandedOver;
        }
    }
    match fs::remove_file(&request) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        _ => warn(&Handover::NoAnswer { app: APP_NAME }),
    }
    Launch::HandedOver
}

fn warn(text: &Handover) {
    rfd::MessageDialog::new()
        .set_title(APP_NAME)
        .set_description(text.to_string())
        .set_level(rfd::MessageLevel::Warning)
        .show();
}

impl Browser {
    pub(super) fn handoff_subscription(&self) -> Subscription<Message> {
        match &self.requests {
            Some(dir) => {
                Subscription::run_with(dir.clone(), watch_requests).map(Message::HandedOver)
            }
            None => Subscription::none(),
        }
    }

    pub(super) fn handed_over(&mut self, paths: &[PathBuf]) -> Task<Message> {
        let shown = match self.place_paths(paths) {
            Some(id) if self.active.is_some() => self.activate(id),
            Some(id) => {
                self.active = Some(id);
                self.show_active(true)
            }
            None => Task::none(),
        };
        Task::batch([shown, bring_to_front()])
    }
}

fn bring_to_front() -> Task<Message> {
    window::latest().then(|id| match id {
        Some(id) => window::is_minimized(id).then(move |minimized| {
            let restore = if minimized == Some(true) {
                window::minimize(id, false)
            } else {
                Task::none()
            };
            restore.chain(window::gain_focus(id))
        }),
        None => Task::none(),
    })
}

#[expect(
    clippy::ptr_arg,
    reason = "Subscription::run_with 的建構函式必須是 fn(&D)，D 是訂閱的識別資料"
)]
pub(super) fn watch_requests(dir: &PathBuf) -> impl Stream<Item = Vec<PathBuf>> + use<> {
    let (sender, receiver) = mpsc::unbounded();
    let folder = dir.clone();
    let forward = sender.clone();
    let watcher = Watcher::with_delay(dir, Depth::Shallow, REQUEST_DELAY, move |_| {
        if let Some(paths) = take_requests(&folder, Duration::MAX) {
            let _ = forward.unbounded_send(paths);
        }
    })
    .ok();
    if let Some(paths) = take_requests(dir, STALE_AFTER) {
        let _ = sender.unbounded_send(paths);
    }
    receiver.map(move |paths| {
        let _alive = &watcher;
        paths
    })
}

#[cfg(windows)]
mod platform {
    #![expect(unsafe_code, reason = "讓已開啟的視窗能移到前景要呼叫 Win32 API")]

    use windows_sys::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};

    pub(super) fn allow_foreground() {
        // SAFETY: AllowSetForegroundWindow 只接受一個數值參數，沒有指標；失敗時只是視窗無法搶到前景。
        unsafe {
            AllowSetForegroundWindow(ASFW_ANY);
        }
    }
}

#[cfg(not(windows))]
mod platform {
    pub(super) fn allow_foreground() {}
}
