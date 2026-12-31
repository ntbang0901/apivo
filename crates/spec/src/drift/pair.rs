//! Which request of the collection is which operation of the specification.

use std::collections::{HashMap, HashSet};

use apivo_store::{RequestDoc, RequestSpec};

/// A request and what it remembers, if anything.
pub(super) struct Side<'a> {
    pub id: &'a str,
    pub doc: &'a RequestDoc,
    pub spec: Option<RequestSpec>,
}

#[derive(Default)]
pub(super) struct Pairs {
    /// (of the collection, of the specification).
    pub pairs: Vec<(usize, usize)>,
    /// An operation and the requests that may be it.
    pub choose: Vec<(usize, Vec<usize>)>,
    pub gone: Vec<usize>,
    pub new: Vec<usize>,
}

/// The path of an address without whose server it is: `None` stands for any parameter.
pub(super) fn path_of(url: &str) -> Vec<Option<&str>> {
    let url = url.split(['?', '#']).next().unwrap_or_default();
    let rest = if let Some(rest) = url.strip_prefix("{{") {
        rest.split_once("}}").map_or("", |(_, rest)| rest)
    } else if let Some((_, rest)) = url.split_once("://") {
        rest.find('/').map_or("", |at| &rest[at..])
    } else {
        url
    };
    rest.split('/')
        .filter(|part| !part.is_empty())
        .map(|part| (!part.starts_with([':', '{'])).then_some(part))
        .collect()
}

/// What a server commonly puts before the paths of the specification.
fn is_base(part: &str) -> bool {
    matches!(part, "api" | "rest")
        || part
            .strip_prefix('v')
            .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|one| one.is_ascii_digit()))
}

/// The same method and path, whoever's server it is and whatever base path it puts in front.
pub(super) fn same_operation(mine: &RequestDoc, theirs: &RequestDoc) -> bool {
    let (ours, given) = (path_of(&mine.url), path_of(&theirs.url));
    let Some(skip) = ours.len().checked_sub(given.len()) else {
        return false;
    };
    mine.method == theirs.method
        && ours[skip..] == given[..]
        && ours[..skip].iter().all(|part| part.is_some_and(is_base))
}

/// Whether the address of a request may be that of an operation, which the user may have put
/// behind a longer prefix or filled with values.
fn may_be(mine: &RequestDoc, theirs: &RequestDoc) -> bool {
    let (ours, given) = (path_of(&mine.url), path_of(&theirs.url));
    let Some(skip) = ours.len().checked_sub(given.len()) else {
        return false;
    };
    mine.method == theirs.method
        && ours[skip..]
            .iter()
            .zip(&given)
            .all(|(own, new)| new.is_none() || own == new)
}

struct Taken {
    mine: HashSet<usize>,
    theirs: HashSet<usize>,
}

impl Taken {
    fn pair(&mut self, out: &mut Pairs, mine: usize, theirs: usize) {
        self.mine.insert(mine);
        self.theirs.insert(theirs);
        out.pairs.push((mine, theirs));
    }
}

/// Pairs the two where `key` names exactly one free request on each side.
fn by_unique(
    out: &mut Pairs,
    taken: &mut Taken,
    mine: &[Side],
    theirs: &[Side],
    key: impl Fn(&Side) -> Option<String>,
) {
    let count = |all: &[Side], used: &HashSet<usize>| {
        let mut found: HashMap<String, Vec<usize>> = HashMap::new();
        for (at, side) in all.iter().enumerate() {
            if !used.contains(&at)
                && let Some(key) = key(side)
            {
                found.entry(key).or_default().push(at);
            }
        }
        found
    };
    let ours = count(mine, &taken.mine);
    let given = count(theirs, &taken.theirs);
    for (key, found) in ours {
        if let ([one], Some([other])) = (&found[..], given.get(&key).map(Vec::as_slice)) {
            taken.pair(out, *one, *other);
        }
    }
}

/// `chosen` holds the user's own matches: the operation and the request.
pub(super) fn pair(
    mine: &[Side],
    theirs: &[Side],
    chosen: &[(String, String)],
    left_out: &[String],
) -> Pairs {
    let mut out = Pairs::default();
    let mut taken = Taken {
        mine: HashSet::new(),
        theirs: HashSet::new(),
    };
    let at = |side: &Side| side.spec.as_ref().map(|spec| spec.at.clone());
    let by_at: HashMap<String, usize> = theirs
        .iter()
        .enumerate()
        .filter_map(|(index, side)| Some((at(side)?, index)))
        .collect();
    for (operation, request) in chosen {
        let ours = mine.iter().position(|side| side.id == request);
        if let (Some(ours), Some(given)) = (ours, by_at.get(operation))
            && !taken.mine.contains(&ours)
        {
            taken.pair(&mut out, ours, *given);
        }
    }
    // Copies of a request carry its mark, so several may be the same operation.
    for (index, side) in mine.iter().enumerate() {
        if taken.mine.contains(&index) {
            continue;
        }
        if let Some(given) = at(side).and_then(|at| by_at.get(&at).copied()) {
            taken.pair(&mut out, index, given);
        }
    }
    let by_id: HashMap<&str, usize> = theirs
        .iter()
        .enumerate()
        .map(|(index, side)| (side.id, index))
        .collect();
    for (index, side) in mine.iter().enumerate() {
        if let Some(given) = by_id.get(side.id).copied()
            && !taken.mine.contains(&index)
            && !taken.theirs.contains(&given)
            && mine[index].doc.method == theirs[given].doc.method
            && path_of(&mine[index].doc.url) == path_of(&theirs[given].doc.url)
        {
            taken.pair(&mut out, index, given);
        }
    }
    by_unique(&mut out, &mut taken, mine, theirs, |side| {
        let spec = side.spec.as_ref()?;
        (!spec.operation.is_empty()).then(|| spec.operation.clone())
    });
    // Only requests that never came from a specification are guessed at by address.
    by_unique(&mut out, &mut taken, mine, theirs, |side| {
        Some(format!("{} {:?}", side.doc.method, path_of(&side.doc.url)))
    });
    // Behind a base path: taken only when neither side could mean anything else.
    let may: Vec<(usize, usize)> = (0..mine.len())
        .filter(|own| !taken.mine.contains(own))
        .flat_map(|own| (0..theirs.len()).map(move |new| (own, new)))
        .filter(|(own, new)| {
            !taken.theirs.contains(new) && same_operation(mine[*own].doc, theirs[*new].doc)
        })
        .collect();
    for (own, new) in &may {
        let alone = may
            .iter()
            .filter(|one| one.0 == *own || one.1 == *new)
            .count()
            == 1;
        if alone {
            taken.pair(&mut out, *own, *new);
        }
    }
    let mut offered = HashSet::new();
    for (index, side) in theirs.iter().enumerate() {
        if taken.theirs.contains(&index) {
            continue;
        }
        if left_out.iter().any(|one| Some(one) == at(side).as_ref()) {
            continue;
        }
        let candidates: Vec<usize> = (0..mine.len())
            .filter(|own| !taken.mine.contains(own) && mine[*own].spec.is_none())
            .filter(|own| may_be(mine[*own].doc, side.doc))
            .collect();
        if candidates.is_empty() {
            out.new.push(index);
        } else {
            offered.extend(candidates.iter().copied());
            out.choose.push((index, candidates));
        }
    }
    // In a collection that never met a specification, everything left over is worth naming; in one
    // that did, the user's own requests are left in peace.
    let never = mine.iter().all(|side| side.spec.is_none());
    out.gone = (0..mine.len())
        .filter(|own| !taken.mine.contains(own) && !offered.contains(own))
        .filter(|own| never || mine[*own].spec.is_some())
        .collect();
    out.pairs.sort_unstable();
    out
}
