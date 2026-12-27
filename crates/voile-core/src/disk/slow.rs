use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::{self, ThreadId};
use std::time::Duration;

static FOLDERS: Mutex<Vec<Arc<Folder>>> = Mutex::new(Vec::new());

/// 測試用：在這個值還活著的期間，讀寫 `folder` 裡的檔案會變慢或停住。
#[derive(Debug)]
pub struct SlowDisk(Arc<Folder>);

#[derive(Debug)]
struct Folder {
    root: PathBuf,
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Debug, Default)]
struct State {
    delay: Duration,
    held: bool,
    visitors: Vec<ThreadId>,
}

impl SlowDisk {
    /// 每次讀寫都多花 `delay`。
    pub fn delaying(folder: &Path, delay: Duration) -> Self {
        Self::with(
            folder,
            State {
                delay,
                ..State::default()
            },
        )
    }

    /// 讀寫一律停住，直到 [`SlowDisk::release`]。
    pub fn held(folder: &Path) -> Self {
        Self::with(
            folder,
            State {
                held: true,
                ..State::default()
            },
        )
    }

    fn with(folder: &Path, state: State) -> Self {
        let folder = Arc::new(Folder {
            root: folder.to_path_buf(),
            state: Mutex::new(state),
            changed: Condvar::new(),
        });
        registered().push(Arc::clone(&folder));
        Self(folder)
    }

    /// 放行停住的讀寫，之後不再停住。
    pub fn release(&self) {
        self.0.lock().held = false;
        self.0.changed.notify_all();
    }

    /// 到目前為止讀寫的次數（含正停住的）。
    pub fn visits(&self) -> usize {
        self.0.lock().visitors.len()
    }

    /// 呼叫這個函式的執行緒是否讀寫過這個資料夾。
    pub fn visited_here(&self) -> bool {
        self.0.lock().visitors.contains(&thread::current().id())
    }
}

impl Drop for SlowDisk {
    fn drop(&mut self) {
        self.release();
        registered().retain(|folder| !Arc::ptr_eq(folder, &self.0));
    }
}

impl Folder {
    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn registered() -> std::sync::MutexGuard<'static, Vec<Arc<Folder>>> {
    FOLDERS.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn reach(path: &Path) {
    let slowed: Vec<Arc<Folder>> = registered()
        .iter()
        .filter(|folder| path.starts_with(&folder.root))
        .cloned()
        .collect();
    for folder in slowed {
        let mut state = folder.lock();
        state.visitors.push(thread::current().id());
        let delay = state.delay;
        while state.held {
            state = folder
                .changed
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
        drop(state);
        thread::sleep(delay);
    }
}
