//! Đi qua mọi phần tử, chia cho nhiều luồng.

use std::{
    collections::{HashMap, HashSet},
    hash::{DefaultHasher, Hash, Hasher},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
};

use s1post_inspect::find::Finder;
use s1post_store::{Doc, GLOBALS, StoreError, Workspace};

use super::{
    SearchFilter, SearchItem, SearchResult, SearchScope,
    hit::{Ruler, SearchHit},
    places::{Piece, Place, Visit, parts_of},
};

/// Số phần tử mỗi luồng nhận một lượt. Có request rất nặng nên không chia đều từ đầu.
const BATCH: usize = 32;
const MOST_WORKERS: usize = 8;

pub(super) struct Source {
    pub id: String,
    pub doc: Arc<Doc>,
    /// Tên các cấp chứa phần tử, collection đứng đầu.
    pub path: Vec<Arc<str>>,
    pub unsaved: bool,
    /// Bản trên đĩa. `None` khi chưa có file.
    pub revision: Option<String>,
}

impl Source {
    pub fn visit(&self, visit: Visit<'_>) {
        parts_of(&self.doc).visit(&mut |piece| {
            // Tên của biến toàn cục do app đặt, người dùng không thấy cũng không đổi được.
            if self.id != GLOBALS || piece.place != Place::Name {
                visit(piece);
            }
        });
    }
}

#[derive(Default)]
pub(super) struct Sources {
    /// Những phần tử qua được bộ lọc, theo thứ tự trong cây.
    pub list: Vec<Source>,
    /// ID những phần tử có file hỏng, nên không biết bên trong có gì.
    pub unread: Vec<String>,
}

pub(super) fn sources(files: &Workspace, scope: &SearchScope) -> Result<Sources, StoreError> {
    let drafts: HashMap<&str, &Doc> = scope
        .drafts
        .iter()
        .map(|draft| (draft.id.as_str(), &draft.doc))
        .collect();
    let mut found = Sources::default();
    let mut seen = HashSet::new();
    let mut collect = |id: &str, path: &[Arc<str>], inside: bool| -> Option<Arc<str>> {
        let entry = files.get(id).ok()?;
        if entry.problem.is_some() && !drafts.contains_key(id) {
            if inside {
                found.unread.push(id.to_owned());
            }
            // Folder hỏng vẫn có thể chứa các phần tử đọc được.
            return Some(entry.doc.name().into());
        }
        let draft = drafts.get(id);
        let doc = draft.map_or_else(|| entry.doc.clone(), |doc| Arc::new((*doc).clone()));
        let name: Arc<str> = doc.name().into();
        seen.insert(id.to_owned());
        if inside && scope.filter.allows(&doc) {
            found.list.push(Source {
                id: id.to_owned(),
                doc,
                path: path.to_vec(),
                unsaved: draft.is_some(),
                revision: Some(entry.revision.clone()),
            });
        }
        Some(name)
    };
    let within = scope.filter.within.as_deref();
    let mut waiting: Vec<(String, Vec<Arc<str>>, bool)> = vec![];
    let roots = files.collections().iter().chain(files.environments());
    let roots: Vec<&String> = roots.collect();
    waiting.extend(
        roots
            .into_iter()
            .rev()
            .map(|id| (id.clone(), vec![], within.is_none())),
    );
    let mut places: HashMap<String, (Vec<Arc<str>>, bool)> = HashMap::new();
    while let Some((id, path, inside)) = waiting.pop() {
        let inside = inside || within == Some(id.as_str());
        let Some(name) = collect(&id, &path, inside) else {
            continue;
        };
        let mut below = path;
        below.push(name);
        for child in files.get(&id)?.children.iter().rev() {
            waiting.push((child.clone(), below.clone(), inside));
        }
        places.insert(id, (below, inside));
    }
    if files.get(GLOBALS).is_ok() && !files.environments().iter().any(|id| id == GLOBALS) {
        collect(GLOBALS, &[], within.is_none());
    }
    for draft in &scope.drafts {
        if seen.contains(&draft.id) {
            continue;
        }
        let place = draft.parent.as_ref().and_then(|parent| places.get(parent));
        let (path, inside) = place.cloned().unwrap_or((vec![], within.is_none()));
        if inside && scope.filter.allows(&draft.doc) {
            found.list.push(Source {
                id: draft.id.clone(),
                doc: Arc::new(draft.doc.clone()),
                path,
                unsaved: true,
                revision: None,
            });
        }
    }
    Ok(found)
}

impl SearchFilter {
    fn allows(&self, doc: &Doc) -> bool {
        let method = match doc {
            Doc::Request(doc) => Some(&doc.method),
            _ => None,
        };
        let tags: &[String] = match doc {
            Doc::Collection(doc) => &doc.tags,
            Doc::Folder(doc) => &doc.tags,
            Doc::Request(doc) => &doc.tags,
            Doc::Environment(_) => &[],
        };
        (self.methods.is_empty() || method.is_some_and(|method| self.methods.contains(method)))
            && (self.tags.is_empty() || tags.iter().any(|tag| self.tags.contains(tag)))
    }
}

/// Kết quả ở một phần tử.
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
    /// Mỗi luồng ngừng dựng `hits` khi đã đủ số này, chỉ đếm tiếp.
    pub limit: usize,
}

impl Scan<'_> {
    /// Mỗi phần tử một kết quả, đúng thứ tự của `sources`.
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
            // Mẫu đã quá nặng với một ô thì với các ô sau cũng vậy.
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
            // Số chỗ khớp cũng nói lên phần nào giá trị bí mật.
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

/// Dấu của những gì đã tìm thấy: phần tử nào, ô nào, chữ gì.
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
