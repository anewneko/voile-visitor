use std::num::NonZero;
use std::panic;
use std::path::Path;
use std::thread;

use super::rank::{self, Scored};
use crate::library::{Filter, FulltextReader, LibraryError, Shard};

const MAX_THREADS: usize = 4;
const MIN_DOCUMENTS_PER_THREAD: usize = 500;

pub(crate) struct Source<'a> {
    pub(crate) reader: &'a FulltextReader,
    pub(crate) file: &'a Path,
    pub(crate) root: &'a Path,
}

pub(crate) fn gather(
    source: &Source<'_>,
    filter: &Filter<'_>,
) -> Result<Vec<Scored>, LibraryError> {
    let threads = thread::available_parallelism()
        .map_or(1, NonZero::get)
        .min(MAX_THREADS);
    let mut shards = source.reader.shards(threads, MIN_DOCUMENTS_PER_THREAD)?;
    let Some(own) = shards.pop() else {
        return Ok(Vec::new());
    };
    let (file, root) = (source.file, source.root);
    thread::scope(|scope| {
        let workers: Vec<_> = shards
            .into_iter()
            .map(|shard| {
                scope.spawn(move || {
                    let reader = FulltextReader::open(file, root)?;
                    score_shard(&reader, filter, shard)
                })
            })
            .collect();
        let mut scored = score_shard(source.reader, filter, own)?;
        for worker in workers {
            let part = worker
                .join()
                .unwrap_or_else(|payload| panic::resume_unwind(payload))?;
            scored.extend(part);
        }
        Ok(scored)
    })
}

fn score_shard(
    reader: &FulltextReader,
    filter: &Filter<'_>,
    shard: Shard,
) -> Result<Vec<Scored>, LibraryError> {
    Ok(reader
        .candidates(filter, shard)?
        .into_iter()
        .map(|candidate| {
            if filter.conceal {
                rank::conceal(candidate)
            } else {
                candidate
            }
        })
        .filter_map(|candidate| rank::score(candidate, filter.terms))
        .collect())
}
