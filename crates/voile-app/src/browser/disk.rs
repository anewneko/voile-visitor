use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use iced::Task;
use iced::futures::channel::oneshot;

use super::Message;

pub(super) const PATIENCE: Duration = Duration::from_millis(20);

type Job = Box<dyn FnOnce() + Send>;

pub(super) struct Disk {
    lanes: Arc<Lanes>,
    patience: Option<Duration>,
    deadline: Instant,
    pub(super) observing: HashMap<PathBuf, bool>,
}

#[derive(Default)]
struct Lanes {
    waiting: Mutex<HashMap<String, VecDeque<Job>>>,
    writes: AtomicUsize,
}

impl Disk {
    pub(super) fn new() -> Self {
        Self {
            lanes: Arc::default(),
            patience: None,
            deadline: Instant::now(),
            observing: HashMap::new(),
        }
    }

    pub(super) fn limit_patience(&mut self, patience: Duration) {
        self.patience = Some(patience);
    }

    pub(super) fn begin_update(&mut self) {
        self.deadline = Instant::now() + self.patience.unwrap_or_default();
    }

    pub(super) fn is_writing(&self) -> bool {
        self.lanes.writes.load(Ordering::SeqCst) > 0
    }

    pub(super) fn fetch<T: Send + 'static>(
        &self,
        path: &Path,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> Receiver<T> {
        let (sender, receiver) = channel();
        self.lanes.push(
            path,
            Box::new(move || {
                let _ = sender.send(work());
            }),
        );
        receiver
    }

    pub(super) fn wait<T>(&self, receiver: &Receiver<T>) -> Result<T, RecvTimeoutError> {
        if self.patience.is_none() {
            return receiver.recv().map_err(|_| RecvTimeoutError::Disconnected);
        }
        receiver.recv_timeout(self.deadline.saturating_duration_since(Instant::now()))
    }

    pub(super) fn read<T: Send + 'static>(
        &self,
        path: &Path,
        work: impl FnOnce() -> T + Send + 'static,
        to_message: impl FnOnce(Option<T>) -> Message + Send + 'static,
    ) -> Task<Message> {
        let (sender, receiver) = oneshot::channel();
        self.lanes.push(
            path,
            Box::new(move || {
                let _ = sender.send(work());
            }),
        );
        Task::future(async move { to_message(receiver.await.ok()) })
    }

    pub(super) fn write<T: Send + 'static>(
        &self,
        path: &Path,
        work: impl FnOnce() -> T + Send + 'static,
        to_message: impl FnOnce(Option<T>) -> Message + Send + 'static,
    ) -> Task<Message> {
        self.lanes.writes.fetch_add(1, Ordering::SeqCst);
        let lanes = Arc::clone(&self.lanes);
        let counted = move || {
            let done = catch_unwind(AssertUnwindSafe(work)).ok();
            lanes.writes.fetch_sub(1, Ordering::SeqCst);
            done
        };
        self.read(path, counted, |done| to_message(done.flatten()))
    }
}

impl Lanes {
    fn lock(&self) -> MutexGuard<'_, HashMap<String, VecDeque<Job>>> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn push(self: &Arc<Self>, path: &Path, job: Job) {
        let lane = path.to_string_lossy().replace('/', "\\").to_lowercase();
        {
            let mut waiting = self.lock();
            if let Some(jobs) = waiting.get_mut(&lane) {
                jobs.push_back(job);
                return;
            }
            waiting.insert(lane.clone(), VecDeque::from([job]));
        }
        let lanes = Arc::clone(self);
        let running = lane.clone();
        let spawned = thread::Builder::new()
            .name("voile-disk".to_owned())
            .spawn(move || lanes.run(&running));
        if spawned.is_err() {
            self.run(&lane);
        }
    }

    fn run(&self, lane: &str) {
        while let Some(job) = self.next(lane) {
            let _ = catch_unwind(AssertUnwindSafe(job));
        }
    }

    fn next(&self, lane: &str) -> Option<Job> {
        let mut waiting = self.lock();
        let job = waiting.get_mut(lane).and_then(VecDeque::pop_front);
        if job.is_none() {
            waiting.remove(lane);
        }
        job
    }
}

pub(crate) struct Parcel<T>(Arc<Mutex<Option<T>>>);

impl<T> Parcel<T> {
    pub(super) fn new(contents: Option<T>) -> Self {
        Self(Arc::new(Mutex::new(contents)))
    }

    pub(super) fn take(&self) -> Option<T> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

impl<T> Clone for Parcel<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T> PartialEq for Parcel<T> {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl<T> fmt::Debug for Parcel<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Parcel")
    }
}
