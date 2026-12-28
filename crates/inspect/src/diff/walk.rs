use std::collections::{HashMap, VecDeque};

use super::{
    Change, ChangeKind, Diff, Form, MOST, Rules, align, lines,
    path::{self, Step},
    print::{self, Shown},
    tree::Item,
};
use crate::{guard::tick, json::Value};

/// Walks down both trees together and records the differences.
pub(super) struct Walk<'a, 'r> {
    rules: &'r Rules,
    path: Vec<Step<'a>>,
    /// With the elements of both sides, to find their lines later.
    found: Vec<(Change, Option<usize>, Option<usize>)>,
    count: usize,
    rearranged: bool,
}

impl<'a, 'r> Walk<'a, 'r> {
    pub fn new(rules: &'r Rules) -> Self {
        Self {
            rules,
            path: vec![],
            found: vec![],
            count: 0,
            rearranged: false,
        }
    }

    /// The right side is reordered to follow the left where order does not matter.
    pub fn compare(&mut self, left: &Item<'a>, right: &mut Item<'a>) {
        tick();
        if left.is_ignored || right.is_ignored || left.node.raw == right.node.raw {
            return;
        }
        if left.is_object() && right.is_object() {
            self.fields(left, right);
        } else if left.is_list() && right.is_list() {
            self.items(left, right);
        } else if left.print != right.print && !self.is_hidden(left, right) {
            self.add(ChangeKind::Changed, Some(left), Some(right));
        }
    }

    fn is_hidden(&self, left: &Item<'_>, right: &Item<'_>) -> bool {
        // A masked number becomes text, so a number on one side still matches the text on the other.
        fn written<'n>(item: &'n Item<'_>) -> Option<&'n str> {
            match &item.node.value {
                Value::Text(text) => Some(text),
                Value::Number => Some(item.node.raw),
                _ => None,
            }
        }
        match (written(left), written(right)) {
            (Some(left), Some(right)) => lines::matches_hidden(left, right, &self.rules.hidden),
            _ => false,
        }
    }

    fn fields(&mut self, left: &Item<'a>, right: &mut Item<'a>) {
        let mut waiting: HashMap<&str, VecDeque<usize>> = HashMap::new();
        for (index, child) in right.children.iter().enumerate() {
            let name = child.name().unwrap_or_default();
            waiting.entry(name).or_default().push_back(index);
        }
        let mut pairs: Vec<align::Pair> = vec![];
        for (index, child) in left.children.iter().enumerate() {
            let name = child.name().unwrap_or_default();
            let other = waiting.get_mut(name).and_then(VecDeque::pop_front);
            pairs.push((Some(index), other));
        }
        let mut rest: Vec<_> = waiting.into_values().flatten().collect();
        rest.sort_unstable();
        pairs.extend(rest.into_iter().map(|index| (None, Some(index))));
        if self.rules.key_order {
            let order = pairs
                .iter()
                .filter(|(own, _)| own.is_some_and(|index| !left.children[index].is_ignored))
                .filter_map(|(_, other)| *other);
            if !order.is_sorted() {
                self.add(ChangeKind::Order, Some(left), Some(right));
            }
        }
        self.pairs(left, right, pairs, !self.rules.key_order);
    }

    fn items(&mut self, left: &Item<'a>, right: &mut Item<'a>) {
        let places = |item: &Item<'_>| -> Vec<usize> {
            (0..item.children.len())
                .filter(|&index| !item.children[index].is_ignored)
                .collect()
        };
        let (own, other) = (places(left), places(right));
        let some_left: Vec<_> = own.iter().map(|&index| &left.children[index]).collect();
        let some_right: Vec<_> = other.iter().map(|&index| &right.children[index]).collect();
        let (pairs, is_moved) = align::pair(&some_left, &some_right, self.rules);
        if is_moved {
            self.add(ChangeKind::Order, Some(left), Some(right));
        }
        let pairs = pairs
            .into_iter()
            .map(|(a, b)| (a.map(|index| own[index]), b.map(|index| other[index])))
            .collect();
        self.pairs(left, right, pairs, self.rules.any_order);
    }

    fn pairs(
        &mut self,
        left: &Item<'a>,
        right: &mut Item<'a>,
        pairs: Vec<align::Pair>,
        may_rearrange: bool,
    ) {
        for &(a, b) in &pairs {
            match (a, b) {
                (Some(a), Some(b)) => {
                    self.path.push(left.children[a].step);
                    self.compare(&left.children[a], &mut right.children[b]);
                    self.path.pop();
                }
                (Some(a), None) => self.lone(ChangeKind::Removed, &left.children[a]),
                (None, Some(b)) => self.lone(ChangeKind::Added, &right.children[b]),
                (None, None) => {}
            }
        }
        if may_rearrange {
            self.rearranged |= rearrange(right, pairs.iter().filter_map(|(_, index)| *index));
        }
    }

    fn lone(&mut self, kind: ChangeKind, item: &Item<'a>) {
        if item.is_ignored {
            return;
        }
        self.path.push(item.step);
        match kind {
            ChangeKind::Removed => self.add(kind, Some(item), None),
            _ => self.add(kind, None, Some(item)),
        }
        self.path.pop();
    }

    fn add(&mut self, kind: ChangeKind, left: Option<&Item<'_>>, right: Option<&Item<'_>>) {
        self.count += 1;
        if self.found.len() == MOST {
            return;
        }
        let (path, pattern) = path::write(&self.path);
        let value = |item: Option<&Item<'_>>| {
            item.filter(|_| kind != ChangeKind::Order)
                .map(|item| print::short(item.node))
        };
        let change = Change {
            kind,
            path,
            pattern,
            left: value(left),
            right: value(right),
            left_line: None,
            right_line: None,
        };
        let id = |item: Option<&Item<'_>>| item.map(|item| item.id);
        self.found.push((change, id(left), id(right)));
    }

    pub fn finish(self, (left, right): (Shown, Shown)) -> Diff {
        let changes = self.found.into_iter().map(|(change, own, other)| Change {
            left_line: own.map(|id| left.lines[id]),
            right_line: other.map(|id| right.lines[id]),
            ..change
        });
        Diff {
            form: Form::Json,
            changes: changes.collect(),
            count: self.count,
            rearranged: self.rearranged,
            left: left.text,
            right: right.text,
            left_skipped: left.skipped,
            right_skipped: right.skipped,
            ..Diff::default()
        }
    }
}

/// Puts the children in this order, unmentioned ones last. `true` when anything moved.
fn rearrange(item: &mut Item<'_>, order: impl Iterator<Item = usize>) -> bool {
    let mut children: Vec<_> = item.children.drain(..).map(Some).collect();
    let mut is_changed = false;
    for index in order {
        is_changed |= index != item.children.len();
        item.children.extend(children[index].take());
    }
    item.children.extend(children.into_iter().flatten());
    is_changed
}
