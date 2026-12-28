//! Walks every item across several threads.

use std::{
    hash::{DefaultHasher, Hash, Hasher},
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
    thread,
};

use s1post_inspect::find::Finder;
use s1post_store::Doc;

use super::{
    SearchItem, SearchResult,
    hit::{Ruler, SearchHit},
    places::{Piece, Place},
    source::{Source, Sources},
};

/// Items each thread takes at once. Some requests are very heavy, so do not split evenly up front.
const BATCH: usize = 32;
const MOST_WORKERS: usize = 8;

/// The result for one item.
#[derive(Default)]
pub(super) struct Matches {
    pub hits: Vec<SearchHit>,
    pub total: usize,
    pub secret: usize,
    pub too_hard: bool,
    stamp: DefaultHasher,
}

pub(super) struct Scan<'a> {
    pub finder: &'a Finder,
    pub places: &'a [Place],
    pub with: Option<&'a str>,
    pub stopped: &'a AtomicBool,
    /// Each thread stops building `hits` at this many and only counts.
    pub limit: usize,
}

impl Scan<'_> {
    /// One result per item, in the order of `sources`.
    pub fn run(&self, sources: &[Source]) -> Vec<Matches> {
        let next = AtomicUsize::new(0);
        let workers = thread::available_parallelism()
            .map_or(1, usize::from)
            .min(MOST_WORKERS)
            .min(sources.len().div_ceil(BATCH));
        let work = || {
            let mut done = vec![];
            let mut built = 0;
            loop {
                let start = next.fetch_add(BATCH, Ordering::Relaxed);
                let Some(batch) = sources.get(start..).filter(|batch| !batch.is_empty()) else {
                    return done;
                };
                let batch = &batch[..batch.len().min(BATCH)];
                let matches: Vec<Matches> = batch
                    .iter()
                    .map(|source| self.item(source, &mut built))
                    .collect();
                done.push((start, matches));
            }
        };
        let mut done: Vec<(usize, Vec<Matches>)> = thread::scope(|scope| {
            let others: Vec<_> = (1..workers).map(|_| scope.spawn(work)).collect();
            let mut done = work();
            for other in others {
                match other.join() {
                    Ok(more) => done.extend(more),
                    Err(panic) => std::panic::resume_unwind(panic),
                }
            }
            done
        });
        done.sort_by_key(|(start, _)| *start);
        done.into_iter().flat_map(|(_, matches)| matches).collect()
    }

    fn item(&self, source: &Source, built: &mut usize) -> Matches {
        let mut matches = Matches::default();
        source.visit(&mut |piece| {
            let is_wanted = self.places.is_empty() || self.places.contains(&piece.place);
            // A pattern too heavy for one field is too heavy for the rest.
            if is_wanted && !matches.too_hard && !self.stopped.load(Ordering::Relaxed) {
                self.piece(&piece, &mut matches, built);
            }
        });
        matches
    }

    fn piece(&self, piece: &Piece<'_>, matches: &mut Matches, built: &mut usize) {
        let Ok(mut found) = self.finder.find(&piece.text) else {
            matches.too_hard = true;
            return;
        };
        if found.is_empty() {
            return;
        }
        if piece.secret {
            // The match count also reveals something about secret values.
            found.truncate(1);
            matches.secret += 1;
        }
        matches.total += found.len();
        piece.at.pointer().hash(&mut matches.stamp);
        if !piece.secret {
            piece.text.hash(&mut matches.stamp);
            for found in &found {
                found.range.hash(&mut matches.stamp);
            }
        }
        let mut ruler = Ruler::default();
        for found in &found {
            if *built >= self.limit {
                return;
            }
            *built += 1;
            let hit = SearchHit::new(piece, found, &mut ruler, self.finder, self.with);
            matches.hits.push(hit);
        }
    }
}

/// Mark of what was found: which item, field and text.
pub(super) fn stamp(sources: &[Source], matches: &[Matches]) -> String {
    let mut stamp = DefaultHasher::new();
    for (source, matches) in sources.iter().zip(matches) {
        if matches.total > 0 {
            source.id.hash(&mut stamp);
            source.unsaved.hash(&mut stamp);
            matches.stamp.finish().hash(&mut stamp);
        }
    }
    format!("{:016x}", stamp.finish())
}

pub(super) fn results(found: Sources, matches: Vec<Matches>, limit: usize) -> SearchResult {
    let sources = &found.list;
    let mut result = SearchResult {
        items: vec![],
        total: matches.iter().map(|matches| matches.total).sum(),
        total_items: matches.iter().filter(|matches| matches.total > 0).count(),
        replaceable: matches
            .iter()
            .map(|matches| matches.total - matches.secret)
            .sum(),
        skipped: vec![],
        unread: found.unread,
        presets: vec![],
        stamp: stamp(sources, &matches),
    };
    let mut left = limit;
    for (source, mut matches) in sources.iter().zip(matches) {
        if matches.too_hard {
            result.skipped.push(source.id.clone());
        }
        matches.hits.truncate(left);
        if matches.hits.is_empty() {
            continue;
        }
        left -= matches.hits.len();
        result.items.push(SearchItem {
            id: source.id.clone(),
            kind: source.doc.kind(),
            name: source.doc.name().to_owned(),
            path: source.path.iter().map(|name| name.to_string()).collect(),
            method: match source.doc.as_ref() {
                Doc::Request(doc) => Some(doc.method.clone()),
                _ => None,
            },
            unsaved: source.unsaved,
            hits: matches.hits,
            total: matches.total,
        });
    }
    result
}
