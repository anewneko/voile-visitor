use std::collections::VecDeque;
use std::hash::{BuildHasher, RandomState};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use voile_core::amend::Stamp;
use voile_core::watch::same_path;

const REMEMBERED: usize = 1000;

pub(crate) struct Versions {
    seed: RandomState,
    issued: Mutex<Issued>,
}

#[derive(Default)]
struct Issued {
    count: u64,
    recent: VecDeque<Version>,
}

struct Version {
    code: String,
    path: PathBuf,
    stamp: Stamp,
}

impl Default for Versions {
    fn default() -> Self {
        Self {
            seed: RandomState::new(),
            issued: Mutex::default(),
        }
    }
}

impl Versions {
    pub(crate) fn issue(&self, path: &Path, stamp: Stamp) -> String {
        let mut issued = self.issued.lock().unwrap_or_else(PoisonError::into_inner);
        issued.count += 1;
        let code = format!("{:016x}", self.seed.hash_one(issued.count));
        if issued.recent.len() == REMEMBERED {
            issued.recent.pop_front();
        }
        issued.recent.push_back(Version {
            code: code.clone(),
            path: path.to_path_buf(),
            stamp,
        });
        code
    }

    pub(crate) fn find(&self, code: &str, path: &Path) -> Option<Stamp> {
        let issued = self.issued.lock().unwrap_or_else(PoisonError::into_inner);
        issued
            .recent
            .iter()
            .rev()
            .find(|version| version.code == code.trim() && same_path(&version.path, path))
            .map(|version| version.stamp)
    }
}
