//! Pairs the elements of two arrays: which one on this side goes with which on the other.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    hash::Hash,
    ops::Range,
    time::{Duration, Instant},
};

use similar::{Algorithm, DiffOp, capture_diff_slices_deadline};

use super::{Rules, tree::Item};
use crate::{guard::tick, json::Value};

pub(super) type Pair = (Option<usize>, Option<usize>);

/// Comparing every pair of two runs longer than this takes too long.
const MOST_PAIRS: usize = 40_000;
/// Less similar than this and two elements are unrelated.
const ALIKE: f64 = 0.4;
/// Field names that usually say who the element is.
const IDENTITIES: [&str; 4] = ["id", "_id", "uuid", "key"];
/// Only this many leading fields are looked at when measuring similarity.
const MOST_FIELDS: usize = 32;

/// The pairs in reading order, and whether any element moved.
pub(super) fn pair(left: &[&Item<'_>], right: &[&Item<'_>], rules: &Rules) -> (Vec<Pair>, bool) {
    if !rules.key.is_empty() {
        let has_key =
            |items: &[&Item<'_>]| items.iter().any(|item| item.field(&rules.key).is_some());
        if has_key(left) && has_key(right) {
            return by_key(left, right, rules);
        }
    }
    let pairs = if rules.any_order {
        in_any_order(left, right)
    } else {
        in_order(left, right)
    };
    (pairs, false)
}

fn by_key(left: &[&Item<'_>], right: &[&Item<'_>], rules: &Rules) -> (Vec<Pair>, bool) {
    let key = |item: &Item<'_>| item.field(&rules.key).map(|field| field.print);
    let mut waiting = Waiting::new(right.iter().map(|item| key(item)));
    let mut pairs: Vec<Pair> = vec![];
    let mut nameless = vec![];
    for (index, item) in left.iter().enumerate() {
        match key(item) {
            Some(key) => pairs.push((Some(index), waiting.take(&key))),
            None => nameless.push(index),
        }
    }
    let is_moved = !pairs.iter().filter_map(|(_, right)| *right).is_sorted();
    pairs.extend(waiting.rest().into_iter().map(|index| (None, Some(index))));
    let others: Vec<usize> = (0..right.len())
        .filter(|&index| key(right[index]).is_none())
        .collect();
    let some_left: Vec<_> = nameless.iter().map(|&index| left[index]).collect();
    let some_right: Vec<_> = others.iter().map(|&index| right[index]).collect();
    let rest = if rules.any_order {
        in_any_order(&some_left, &some_right)
    } else {
        in_order(&some_left, &some_right)
    };
    pairs.extend(rest.into_iter().map(|(left, right)| {
        (
            left.map(|index| nameless[index]),
            right.map(|index| others[index]),
        )
    }));
    (pairs, is_moved && !rules.any_order)
}

/// Elements nobody claimed, found by key; the earlier one claims first.
struct Waiting<K> {
    places: HashMap<K, VecDeque<usize>>,
}

impl<K: Hash + Eq> Waiting<K> {
    fn new(keys: impl Iterator<Item = Option<K>>) -> Self {
        let mut places: HashMap<K, VecDeque<usize>> = HashMap::new();
        for (index, key) in keys.enumerate() {
            if let Some(key) = key {
                places.entry(key).or_default().push_back(index);
            }
        }
        Self { places }
    }

    fn take(&mut self, key: &K) -> Option<usize> {
        self.places.get_mut(key)?.pop_front()
    }

    fn rest(self) -> Vec<usize> {
        let mut rest: Vec<_> = self.places.into_values().flatten().collect();
        rest.sort_unstable();
        rest
    }
}

fn in_any_order(left: &[&Item<'_>], right: &[&Item<'_>]) -> Vec<Pair> {
    let mut waiting = Waiting::new(right.iter().map(|item| Some(item.print)));
    let mut chosen: Vec<Option<usize>> =
        left.iter().map(|item| waiting.take(&item.print)).collect();
    let mut rest = waiting.rest();
    let mut lonely: Vec<usize> = (0..left.len()).filter(|&at| chosen[at].is_none()).collect();
    if lonely.len() * rest.len() > MOST_PAIRS {
        let mut waiting = Waiting::new((0..right.len()).map(|index| {
            let is_free = rest.binary_search(&index).is_ok();
            identity(right[index]).filter(|_| is_free)
        }));
        for &index in &lonely {
            chosen[index] = identity(left[index]).and_then(|name| waiting.take(&name));
        }
        lonely.retain(|&index| chosen[index].is_none());
        let taken: HashSet<_> = chosen.iter().flatten().collect();
        rest.retain(|index| !taken.contains(index));
    }
    if lonely.len() * rest.len() <= MOST_PAIRS {
        let mut scores = vec![];
        for &a in &lonely {
            for &b in &rest {
                scores.push((alike(left[a], right[b], 0), a, b));
            }
        }
        scores.retain(|(score, ..)| *score >= ALIKE);
        scores.sort_by(|a, b| b.0.total_cmp(&a.0).then((a.1, a.2).cmp(&(b.1, b.2))));
        let mut taken = HashSet::new();
        for (_, a, b) in scores {
            if chosen[a].is_none() && taken.insert(b) {
                chosen[a] = Some(b);
            }
        }
        rest.retain(|index| !taken.contains(index));
    }
    let lonely: Vec<usize> = (0..left.len()).filter(|&at| chosen[at].is_none()).collect();
    if lonely.len() == rest.len() {
        for (a, b) in lonely.into_iter().zip(rest.drain(..)) {
            chosen[a] = Some(b);
        }
    }
    let kept = chosen
        .into_iter()
        .enumerate()
        .map(|(index, other)| (Some(index), other));
    kept.chain(rest.into_iter().map(|index| (None, Some(index))))
        .collect()
}

fn in_order(left: &[&Item<'_>], right: &[&Item<'_>]) -> Vec<Pair> {
    let prints =
        |items: &[&Item<'_>]| -> Vec<u64> { items.iter().map(|item| item.print).collect() };
    // Long enough for any real array; the comparison also has an overall limit outside.
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut pairs = vec![];
    for block in blocks(&prints(left), &prints(right), deadline) {
        match block {
            Block::Same(a, b) => pairs.push((Some(a), Some(b))),
            Block::Other(a, b) => between(left, right, a, b, &mut pairs),
        }
    }
    pairs
}

pub(super) enum Block {
    Same(usize, usize),
    /// The two runs between identical places; one of them may be empty.
    Other(Range<usize>, Range<usize>),
}

/// Splits two sequences into identical places and differing runs, keeping the order.
pub(super) fn blocks<'a, T: Hash + Eq + Ord>(
    left: &'a [T],
    right: &'a [T],
    deadline: Instant,
) -> Vec<Block> {
    // What only one side has never matches. Dropping it first keeps very different texts fast to compare.
    let shared = |own: &[T], other: &[T]| -> Vec<usize> {
        let other: HashSet<&T> = other.iter().collect();
        (0..own.len())
            .filter(|&index| other.contains(&own[index]))
            .collect()
    };
    let (some_left, some_right) = (shared(left, right), shared(right, left));
    let pick = |items: &'a [T], chosen: &[usize]| -> Vec<&'a T> {
        chosen.iter().map(|&index| &items[index]).collect()
    };
    let ops = capture_diff_slices_deadline(
        Algorithm::Myers,
        &pick(left, &some_left),
        &pick(right, &some_right),
        Some(deadline),
    );
    let mut found = vec![];
    let (mut a, mut b) = (0, 0);
    let gap = |found: &mut Vec<Block>, left: Range<usize>, right: Range<usize>| {
        if !left.is_empty() || !right.is_empty() {
            found.push(Block::Other(left, right));
        }
    };
    for op in ops {
        let DiffOp::Equal {
            old_index,
            new_index,
            len,
        } = op
        else {
            continue;
        };
        for step in 0..len {
            let (next_a, next_b) = (some_left[old_index + step], some_right[new_index + step]);
            gap(&mut found, a..next_a, b..next_b);
            found.push(Block::Same(next_a, next_b));
            (a, b) = (next_a + 1, next_b + 1);
        }
    }
    gap(&mut found, a..left.len(), b..right.len());
    found
}

fn between(
    left: &[&Item<'_>],
    right: &[&Item<'_>],
    mut a: Range<usize>,
    mut b: Range<usize>,
    pairs: &mut Vec<Pair>,
) {
    if !a.is_empty() && !b.is_empty() && a.len() * b.len() <= MOST_PAIRS {
        let (start_a, start_b) = (a.start, b.start);
        for (next_a, next_b) in most_alike(&left[a.clone()], &right[b.clone()]) {
            let (next_a, next_b) = (start_a + next_a, start_b + next_b);
            unrelated(a.start..next_a, b.start..next_b, pairs);
            pairs.push((Some(next_a), Some(next_b)));
            a = next_a + 1..a.end;
            b = next_b + 1..b.end;
        }
    } else if !a.is_empty() && !b.is_empty() {
        let names = |items: &[&Item<'_>]| -> Vec<(usize, u64)> {
            // Without saying who it is, it only matches an identical element, and those are already paired.
            let name = |item: &&Item<'_>| identity(item).unwrap_or((IDENTITIES.len(), item.print));
            items.iter().map(name).collect()
        };
        let deadline = Instant::now() + Duration::from_secs(3);
        let (start_a, start_b) = (a.start, b.start);
        let found = blocks(&names(&left[a]), &names(&right[b]), deadline);
        for block in found {
            match block {
                Block::Same(a, b) => pairs.push((Some(start_a + a), Some(start_b + b))),
                Block::Other(a, b) => unrelated(
                    start_a + a.start..start_a + a.end,
                    start_b + b.start..start_b + b.end,
                    pairs,
                ),
            }
        }
        return;
    }
    unrelated(a, b, pairs);
}

/// The field name and fingerprint of the field that says who the element is.
fn identity(item: &Item<'_>) -> Option<(usize, u64)> {
    let mut names = IDENTITIES.iter().enumerate();
    let (index, field) = names.find_map(|(index, name)| Some((index, item.field(name)?)))?;
    (!field.is_ignored).then_some((index, field.print))
}

/// Two runs with nothing in common. With equal lengths, each element was most likely changed in place.
fn unrelated(a: Range<usize>, b: Range<usize>, pairs: &mut Vec<Pair>) {
    if a.len() == b.len() {
        pairs.extend(a.zip(b).map(|(a, b)| (Some(a), Some(b))));
    } else {
        pairs.extend(a.map(|index| (Some(index), None)));
        pairs.extend(b.map(|index| (None, Some(index))));
    }
}

/// The order-preserving pairing with the highest total similarity.
fn most_alike(left: &[&Item<'_>], right: &[&Item<'_>]) -> Vec<(usize, usize)> {
    let width = right.len() + 1;
    let mut best = vec![0f64; (left.len() + 1) * width];
    let mut scores = vec![0f64; left.len() * right.len()];
    for a in (0..left.len()).rev() {
        for b in (0..right.len()).rev() {
            let score = alike(left[a], right[b], 0);
            scores[a * right.len() + b] = score;
            let skip = best[(a + 1) * width + b].max(best[a * width + b + 1]);
            let keep = best[(a + 1) * width + b + 1] + score;
            best[a * width + b] = if score >= ALIKE { keep.max(skip) } else { skip };
        }
    }
    let mut found = vec![];
    let (mut a, mut b) = (0, 0);
    while a < left.len() && b < right.len() {
        let score = scores[a * right.len() + b];
        let here = best[a * width + b];
        if score >= ALIKE && here == best[(a + 1) * width + b + 1] + score {
            found.push((a, b));
            (a, b) = (a + 1, b + 1);
        } else if here == best[(a + 1) * width + b] {
            a += 1;
        } else {
            b += 1;
        }
    }
    found
}

/// From 0, unrelated, to 1, identical.
fn alike(left: &Item<'_>, right: &Item<'_>, depth: usize) -> f64 {
    tick();
    if left.print == right.print {
        return 1.0;
    }
    match (&left.node.value, &right.node.value) {
        (Value::Object(_), Value::Object(_)) => {
            let identity = IDENTITIES
                .iter()
                .find_map(|name| Some((left.field(name)?, right.field(name)?)))
                .filter(|(a, _)| !a.is_ignored);
            match identity {
                Some((a, b)) if a.print == b.print => 0.9,
                Some(_) => fields_alike(left, right, depth).min(0.3),
                None => fields_alike(left, right, depth),
            }
        }
        (Value::List(_), Value::List(_)) => {
            let prints = |item: &Item<'_>| -> HashSet<u64> {
                let children = item.children.iter().take(MOST_FIELDS);
                children.map(|child| child.print).collect()
            };
            let (a, b) = (prints(left), prints(right));
            let most = a.len().max(b.len()).max(1);
            (a.intersection(&b).count() as f64 / most as f64).max(0.2)
        }
        (Value::Text(_), Value::Text(_)) | (Value::Number, Value::Number) => 0.2,
        _ => 0.0,
    }
}

fn fields_alike(left: &Item<'_>, right: &Item<'_>, depth: usize) -> f64 {
    if depth > 2 {
        return 0.2;
    }
    let fields = |item: &Item<'_>| {
        item.children
            .iter()
            .filter(|child| !child.is_ignored)
            .count()
    };
    let (mut common, mut score) = (0, 0.0);
    for child in left.children.iter().take(MOST_FIELDS) {
        if child.is_ignored {
            continue;
        }
        if let Some(other) = child.name().and_then(|name| right.field(name)) {
            common += 1;
            score += alike(child, other, depth + 1);
        }
    }
    let most = fields(left).min(MOST_FIELDS) + fields(right).min(MOST_FIELDS);
    score / most.saturating_sub(common).max(1) as f64
}
