use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher as _};

use super::debounce::Debouncer;
use super::react::WatchError;

/// 最後一個事件之後等這麼久沒有新事件，才回報變動（編輯器存檔常連續觸發多個事件）。
pub const DEFAULT_DELAY: Duration = Duration::from_millis(200);

/// 事件持續不斷時（例如 AI 逐段寫入），最晚在第一個事件之後這麼久回報一次。
pub const MAX_WAIT: Duration = Duration::from_secs(1);

/// 監看的範圍。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Depth {
    /// 只看資料夾這一層（已開啟的檔案用這個）。
    Shallow,
    /// 包含所有子資料夾（整個書庫用這個）。
    Recursive,
}

/// 監看一個資料夾。變動合併後在背景執行緒呼叫 `on_change`，傳入變動過的路徑（不重複）。
///
/// 回報的路徑可能是資料夾本身，表示事件遺失、資料夾內的檔案都要重新檢查（見 [`super::concerns`]）。
/// drop 時停止監看，背景執行緒隨之結束。
pub struct Watcher {
    _inner: RecommendedWatcher,
}

impl Watcher {
    /// 開始監看 `dir`，使用預設的合併時間 [`DEFAULT_DELAY`]。
    pub fn new(
        dir: &Path,
        depth: Depth,
        on_change: impl FnMut(Vec<PathBuf>) + Send + 'static,
    ) -> Result<Self, WatchError> {
        Self::with_delay(dir, depth, DEFAULT_DELAY, on_change)
    }

    /// 開始監看 `dir`：最後一個事件之後 `delay` 沒有新事件才回報，最晚不超過 [`MAX_WAIT`]。
    pub fn with_delay(
        dir: &Path,
        depth: Depth,
        delay: Duration,
        on_change: impl FnMut(Vec<PathBuf>) + Send + 'static,
    ) -> Result<Self, WatchError> {
        let failed = |source| WatchError::Watch {
            path: dir.to_path_buf(),
            source,
        };
        let (sender, receiver) = mpsc::channel();
        let root = dir.to_path_buf();
        let mut inner =
            notify::recommended_watcher(move |result: notify::Result<notify::Event>| {
                for path in changed_paths(result, &root) {
                    let _ = sender.send(path);
                }
            })
            .map_err(failed)?;
        let mode = match depth {
            Depth::Shallow => RecursiveMode::NonRecursive,
            Depth::Recursive => RecursiveMode::Recursive,
        };
        inner.watch(dir, mode).map_err(failed)?;
        let debouncer = Debouncer::new(delay, MAX_WAIT);
        thread::Builder::new()
            .name("voile-watch".to_owned())
            .spawn(move || forward(&receiver, debouncer, on_change))
            .map_err(|error| failed(notify::Error::io(error)))?;
        Ok(Self { _inner: inner })
    }
}

fn changed_paths(result: notify::Result<notify::Event>, root: &Path) -> Vec<PathBuf> {
    match result {
        Ok(event) if event.need_rescan() => vec![root.to_path_buf()],
        Ok(event) if matches!(event.kind, EventKind::Access(_)) => Vec::new(),
        Ok(event) => event.paths,
        Err(_) => vec![root.to_path_buf()],
    }
}

fn forward(
    receiver: &Receiver<PathBuf>,
    mut debouncer: Debouncer,
    mut on_change: impl FnMut(Vec<PathBuf>),
) {
    loop {
        let next = match debouncer.deadline() {
            None => receiver.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(deadline) => {
                receiver.recv_timeout(deadline.saturating_duration_since(Instant::now()))
            }
        };
        match next {
            Ok(path) => debouncer.push(path, Instant::now()),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        if let Some(paths) = debouncer.take_due(Instant::now()) {
            on_change(paths);
        }
    }
}
