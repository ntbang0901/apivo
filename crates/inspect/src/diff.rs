//! Compares two contents: JSON by data, other text by line.

mod align;
mod answer;
mod lines;
mod path;
mod print;
mod tree;
mod walk;

use std::time::Duration;

pub use answer::{Answer, Answers, Body, HeaderChange, answers};
use path::Patterns;
use tree::Item;
use walk::Walk;

use crate::{
    guard::{self, Stopped},
    json,
};

/// The list of differences keeps only this many. Nobody reads them all, and the count stays complete.
pub(crate) const MOST: usize = 1000;

/// How loose or strict to compare. By default key order is ignored and array order kept.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rules {
    pub key_order: bool,
    pub any_order: bool,
    /// Array elements are matched by this field, such as `id`. Empty matches them by similarity.
    pub key: String,
    /// Not compared: a path in the body (`$.items[*].id`), a header (`header:Date`) or `status`.
    pub ignored: Vec<String>,
    /// The text standing in for a masked value; it matches any text. Empty means there is none.
    pub hidden: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    Removed,
    Changed,
    Order,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Form {
    Json,
    #[default]
    Text,
    Bytes,
    /// One side no longer has a body, so there is nothing to compare.
    Missing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub kind: ChangeKind,
    /// The JSONPath to the place, on the left side unless only the right has it. Empty when comparing by line.
    pub path: String,
    /// The same with array indexes as `[*]`, to ignore that place in every element.
    pub pattern: String,
    /// The value, shortened.
    pub left: Option<String>,
    pub right: Option<String>,
    /// Lines in `Diff::left` and `Diff::right`, counted from 1.
    pub left_line: Option<usize>,
    pub right_line: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Diff {
    pub form: Form,
    pub changes: Vec<Change>,
    /// Counts the differences no longer in `changes` too.
    pub count: usize,
    /// The two texts to put side by side, wrapped and indented the same way.
    pub left: String,
    pub right: String,
    /// The right side was reordered to follow the left.
    pub rearranged: bool,
    /// Line ranges not compared, ends included.
    pub left_skipped: Vec<(usize, usize)>,
    pub right_skipped: Vec<(usize, usize)>,
    /// Ignore paths that could not be read.
    pub unread: Vec<String>,
    /// Why the two could not be compared by data although both are JSON.
    pub problem: Option<String>,
}

/// Whether an ignore path is written correctly.
pub fn check(ignored: &str) -> Result<(), String> {
    path::read(ignored).map(drop)
}

/// Past `limit`, switch to comparing by line, which gets the same time limit.
pub fn texts(left: &str, right: &str, rules: &Rules, limit: Duration) -> Diff {
    let patterns = Patterns::new(&rules.ignored);
    let unread = patterns.unread.clone();
    let too_deep = [left, right]
        .iter()
        .any(|text| json::is_deeper_than(text, json::DEEPEST));
    let mut problem = None;
    if !too_deep {
        match guard::within(limit, || structured(left, right, rules, &patterns)) {
            Ok(Some(diff)) => return Diff { unread, ..diff },
            Ok(None) => {}
            Err(why) => problem = Some(explain(why).to_owned()),
        }
    }
    let pretty = |text: &str| json::pretty(text, "  ").ok();
    let diff = match (pretty(left), pretty(right)) {
        (Some(left), Some(right)) if problem.is_some() => {
            lines::compare(&left, &right, &rules.hidden, limit)
        }
        _ => lines::compare(left, right, &rules.hidden, limit),
    };
    Diff {
        unread,
        problem,
        ..diff
    }
}

fn explain(why: Stopped) -> &'static str {
    match why {
        Stopped::TooLong => {
            "both sides are too large to compare as data, so they are compared by line"
        }
        Stopped::TooDeep => "this JSON is nested too deeply, so it is compared by line",
        Stopped::TooBig | Stopped::Broken => {
            "comparing as data failed inside the app, so it is compared by line"
        }
    }
}

/// `None` when either side is not exactly one JSON value.
fn structured(left: &str, right: &str, rules: &Rules, patterns: &Patterns) -> Option<Diff> {
    let (left, right) = (json::parse(left).ok()?, json::parse(right).ok()?);
    let left = Item::root(&left, rules, patterns);
    let mut right = Item::root(&right, rules, patterns);
    let mut walk = Walk::new(rules);
    walk.compare(&left, &mut right);
    let shown = (print::print(&left), print::print(&right));
    Some(walk.finish(shown))
}
