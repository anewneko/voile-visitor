use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use iced::futures::channel::mpsc as stream;
use iced::futures::{Stream, StreamExt};
use voile_core::library::{Library, LibraryEntry, LibraryError, LibraryId, Progress, ScanReport};
use voile_core::watch::{Depth, Watcher};

const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);
const CANCEL_CHECK: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Job {
    pub(crate) entry: LibraryEntry,
    pub(crate) index_file: PathBuf,
    pub(crate) generation: u64,
    pub(crate) rebuild: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Status {
    Opening,
    Scanning {
        done: usize,
        total: usize,
    },
    Ready {
        count: usize,
        archived: usize,
        rebuilt: bool,
    },
    Unavailable {
        reason: String,
        count: usize,
    },
    Failed(String),
}

pub(crate) fn watch_library(job: &Job) -> impl Stream<Item = (LibraryId, Status)> + use<> {
    let (sender, receiver) = stream::unbounded();
    let id = job.entry.id().clone();
    let job = job.clone();
    let spawned = thread::Builder::new()
        .name("voile-library".to_owned())
        .spawn({
            let sender = sender.clone();
            move || run(&job, &sender)
        });
    if let Err(error) = spawned {
        let _ = sender.unbounded_send(Status::Failed(error.to_string()));
    }
    receiver.map(move |status| (id.clone(), status))
}

fn run(job: &Job, sender: &stream::UnboundedSender<Status>) {
    let send = |status| sender.unbounded_send(status).is_ok();
    if !send(Status::Opening) {
        return;
    }
    let (paths_sender, paths) = mpsc::channel();
    let watcher = Watcher::new(job.entry.root(), Depth::Recursive, move |changed| {
        let _ = paths_sender.send(changed);
    });
    let mut library = match Library::open(&job.entry, &job.index_file) {
        Ok(library) => library,
        Err(error) => {
            send(Status::Failed(error.to_string()));
            return;
        }
    };
    let rebuilt = library.was_rebuilt();
    let mut last = Instant::now();
    let progress = |progress: Progress| {
        if last.elapsed() >= PROGRESS_INTERVAL {
            last = Instant::now();
            let _ = sender.unbounded_send(Status::Scanning {
                done: progress.done,
                total: progress.total,
            });
        }
    };
    let result = if job.rebuild {
        library.rebuild(progress)
    } else {
        library.scan(progress)
    };
    let mut reported = status_after(&library, result.map(drop), rebuilt);
    if !send(reported.clone()) {
        return;
    }
    let Ok(_watcher) = watcher else {
        return;
    };
    loop {
        match paths.recv_timeout(CANCEL_CHECK) {
            Ok(changed) => {
                let result = library.apply(&changed);
                let unchanged = result.as_ref().is_ok_and(ScanReport::is_empty);
                let status = status_after(&library, result.map(drop), false);
                if unchanged && status == reported {
                    continue;
                }
                reported = status.clone();
                if !send(status) {
                    return;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) if !sender.is_closed() => {}
            Err(_) => return,
        }
    }
}

fn status_after(library: &Library, result: Result<(), LibraryError>, rebuilt: bool) -> Status {
    let count = library.count();
    match (result, count) {
        (Ok(()), Ok(count)) => Status::Ready {
            count,
            archived: library.archived_count().unwrap_or(0),
            rebuilt,
        },
        (Err(error @ LibraryError::Unavailable { .. }), count) => Status::Unavailable {
            reason: error.to_string(),
            count: count.unwrap_or(0),
        },
        (Err(error), _) | (Ok(()), Err(error)) => Status::Failed(error.to_string()),
    }
}
