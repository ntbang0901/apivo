use std::{
    borrow::Cow,
    hash::{DefaultHasher, Hash, Hasher},
};

use super::{
    Rules,
    path::{Patterns, State, Step},
};
use crate::{
    guard::tick,
    json::{Node, Value},
};

/// A value with a fingerprint of what gets compared, to tell at once whether two large branches are the same.
#[derive(Debug)]
pub(super) struct Item<'a> {
    pub step: Step<'a>,
    pub node: &'a Node<'a>,
    /// Equal on both sides means the compared data is the same.
    pub print: u64,
    pub is_ignored: bool,
    pub children: Vec<Item<'a>>,
    /// Position when walking the source from top to bottom.
    pub id: usize,
}

struct Builder<'r> {
    rules: &'r Rules,
    patterns: &'r Patterns,
    count: usize,
}

impl<'a> Item<'a> {
    pub fn root(node: &'a Node<'a>, rules: &Rules, patterns: &Patterns) -> Self {
        let mut builder = Builder {
            rules,
            patterns,
            count: 0,
        };
        let is_ignored = patterns.is_whole();
        let state = if is_ignored {
            State::new()
        } else {
            patterns.start()
        };
        builder.build(Step::Index(0), node, &state, is_ignored)
    }

    pub fn is_list(&self) -> bool {
        matches!(self.node.value, Value::List(_))
    }

    pub fn is_object(&self) -> bool {
        matches!(self.node.value, Value::Object(_))
    }

    pub fn name(&self) -> Option<&'a str> {
        match self.step {
            Step::Name(name) if self.id > 0 => Some(name),
            _ => None,
        }
    }

    pub fn field(&self, wanted: &str) -> Option<&Self> {
        self.children
            .iter()
            .find(|child| child.name() == Some(wanted))
    }
}

impl Builder<'_> {
    fn build<'a>(
        &mut self,
        step: Step<'a>,
        node: &'a Node<'a>,
        state: &State,
        is_ignored: bool,
    ) -> Item<'a> {
        tick();
        let id = self.count;
        self.count += 1;
        let mut hasher = DefaultHasher::new();
        let mut children = vec![];
        match &node.value {
            Value::Null => 0u8.hash(&mut hasher),
            Value::Bool(value) => (1u8, value).hash(&mut hasher),
            Value::Number | Value::Made(_) => (2u8, number(node.raw)).hash(&mut hasher),
            Value::Text(text) => (3u8, text).hash(&mut hasher),
            Value::List(items) => {
                4u8.hash(&mut hasher);
                children = items
                    .iter()
                    .enumerate()
                    .map(|(index, item)| self.child(Step::Index(index), item, state))
                    .collect();
                self.together(&children, self.rules.any_order, &mut hasher);
            }
            Value::Object(fields) => {
                5u8.hash(&mut hasher);
                children = fields
                    .iter()
                    .map(|(name, value)| self.child(Step::Name(name), value, state))
                    .collect();
                self.together(&children, !self.rules.key_order, &mut hasher);
            }
        }
        Item {
            step,
            node,
            print: hasher.finish(),
            is_ignored,
            children,
            id,
        }
    }

    fn child<'a>(&mut self, step: Step<'a>, node: &'a Node<'a>, state: &State) -> Item<'a> {
        if state.is_empty() {
            return self.build(step, node, state, false);
        }
        let (state, is_ignored) = self.patterns.step(state, step);
        // Inside an ignored place there is nothing left to compare.
        let state = if is_ignored { State::new() } else { state };
        self.build(step, node, &state, is_ignored)
    }

    fn together(&self, children: &[Item<'_>], any_order: bool, hasher: &mut DefaultHasher) {
        let prints = children
            .iter()
            .filter(|child| !child.is_ignored)
            .map(|child| {
                let mut own = DefaultHasher::new();
                if let Step::Name(name) = child.step {
                    name.hash(&mut own);
                }
                child.print.hash(&mut own);
                own.finish()
            });
        if any_order {
            // Addition gives the same result whatever order the elements are in.
            let (sum, count) = prints.fold((0u64, 0u64), |(sum, count), print| {
                (sum.wrapping_add(print), count + 1)
            });
            (sum, count).hash(hasher);
        } else {
            prints.for_each(|print| print.hash(hasher));
        }
    }
}

/// Numbers written one way: `1`, `1.0` and `10e-1` are the same. No floating point, so long numbers stay exact.
fn number(raw: &str) -> (bool, Cow<'_, str>, i64) {
    let (is_negative, raw) = match raw.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, raw),
    };
    let (digits, exponent) = raw.split_once(['e', 'E']).unwrap_or((raw, "0"));
    let Ok(mut exponent) = exponent.parse::<i64>() else {
        return (is_negative, Cow::Borrowed(raw), i64::MAX);
    };
    let digits = match digits.split_once('.') {
        None => Cow::Borrowed(digits),
        Some((whole, part)) => {
            exponent = exponent.saturating_sub_unsigned(part.len() as u64);
            Cow::Owned(format!("{whole}{part}"))
        }
    };
    let short = digits.trim_end_matches('0');
    exponent = exponent.saturating_add_unsigned((digits.len() - short.len()) as u64);
    let short = short.trim_start_matches('0');
    if short.is_empty() {
        return (false, Cow::Borrowed("0"), 0);
    }
    (is_negative, Cow::Owned(short.to_owned()), exponent)
}
