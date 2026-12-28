//! Find passwords, tokens and keys left in plain text.
//!
//! This crate opens no files, makes no network calls and never returns a value it found: a result only has
//! the position in the given text and a masked copy. The caller keeps the text and slices it when needed.

mod benign;
mod comments;
mod custom;
mod fields;
mod ignore;
mod mask;
mod random;
mod rules;
mod shapes;
mod walk;

use std::{cmp::Reverse, collections::BTreeMap, ops::Range};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use comments::comments;
pub use custom::{CustomPattern, PATTERNS_KEY, PatternProblem};
pub use ignore::{IGNORE_FILE, Ignored, Ignores, SHORT, hash, new_salt};
pub use mask::mask_match;
pub use rules::manage_page;
pub use shapes::kinds;
pub use walk::{Piece, walk};

/// How sure it is that this is a secret, the surest last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "ScanConfidence")]
pub enum Confidence {
    /// A random-looking string in a suspicious place.
    Low,
    /// A literal in a field with a sensitive name.
    Medium,
    /// Exactly the shape of one provider's key.
    High,
    /// Equal to a value held in a secret variable or the vault.
    Certain,
}

/// The kinds that belong to no particular provider.
pub mod rule {
    pub const KNOWN: &str = "known";
    pub const FIELD: &str = "field";
    pub const RANDOM: &str = "random";
    pub const CUSTOM: &str = "custom";
    pub const PRIVATE_KEY: &str = "private-key";
    pub const JWT: &str = "jwt";
    pub const CONNECTION: &str = "connection";
    pub const URL_PASSWORD: &str = "url-password";
}

/// Where the text comes from, which decides how to read it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Context<'a> {
    /// The value of a named field: header, param, variable, authentication field.
    Field(&'a str),
    /// Like `Field`, for a field that always holds a secret whatever its name, such as the value of API key auth.
    Secret(&'a str),
    Url,
    /// Free text: a body, a description, any file.
    Text,
    /// Source code, where `token = getToken()` is not a secret.
    Code,
}

impl<'a> Context<'a> {
    /// Name of the header, param or variable, empty when the field has none.
    pub fn name(self) -> &'a str {
        match self {
            Self::Field(name) | Self::Secret(name) => name,
            Self::Url | Self::Text | Self::Code => "",
        }
    }
}

/// A spot suspected to be a secret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub rule: &'static str,
    /// Name of the provider's key type, or of a custom pattern. Empty for the generic kinds.
    pub label: String,
    pub confidence: Confidence,
    /// Position in bytes within the given text.
    pub range: Range<usize>,
    pub masked: String,
}

impl Finding {
    /// Name of the kind, for command line output.
    pub fn kind_name(&self) -> String {
        let generic = match self.rule {
            rule::KNOWN => "value of a secret variable or the vault",
            rule::FIELD => "literal value in a sensitive field",
            rule::RANDOM => "suspicious random string",
            rule::PRIVATE_KEY => "private key",
            rule::JWT => "JWT",
            rule::CONNECTION => "connection string with a password",
            rule::URL_PASSWORD => "password in a URL",
            _ => return self.label.clone(),
        };
        generic.to_owned()
    }
}

/// A named field in a file that is only examined as raw text.
#[derive(Clone, Copy, Debug)]
pub struct NamedField<'a> {
    /// Name of what holds the field, so the reader can find it.
    pub owner: &'a str,
    pub name: &'a str,
    pub value: &'a str,
}

/// A spot found by examining the whole file as raw text.
pub struct Found<'a> {
    /// The field that holds it, `None` when it is elsewhere in the file.
    pub field: Option<NamedField<'a>>,
    pub value: String,
    /// Position within the whole file.
    pub finding: Finding,
}

/// A spot found, before overlapping ones are dropped.
struct Candidate {
    rule: &'static str,
    label: String,
    confidence: Confidence,
    range: Range<usize>,
}

impl Candidate {
    fn new(rule: &'static str, confidence: Confidence, range: Range<usize>) -> Self {
        Self {
            rule,
            label: String::new(),
            confidence,
            range,
        }
    }

    /// When two readings see the same spot, the more informative one wins.
    fn rank(&self) -> u8 {
        match self.rule {
            rule::RANDOM => 0,
            rule::FIELD => 1,
            rule::CUSTOM => 3,
            rule::KNOWN => 2,
            _ => 4,
        }
    }
}

type IsSecretName = Box<dyn Fn(&str) -> bool + Send + Sync>;

/// A prepared scanner, reusable across many texts.
pub struct Scanner {
    is_secret_name: IsSecretName,
    /// Values of secret variables and the vault, longest first.
    known: Vec<String>,
    custom: Vec<custom::Compiled>,
    shapes: shapes::Index,
}

/// Anything shorter matches ordinary text too often to count as a leak.
const SHORTEST_KNOWN: usize = 6;
/// Anything shorter has to stand alone: the password `vietnam` is not inside the word `vietnamese`.
const UNMISTAKABLE: usize = 16;

fn stands_apart(text: &str, range: &Range<usize>) -> bool {
    let joins = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    range.len() >= UNMISTAKABLE
        || !joins(text[..range.start].chars().next_back())
            && !joins(text[range.end..].chars().next())
}

impl Scanner {
    /// `is_secret_name` says whether a header, param or variable name sounds like a secret. The app and the
    /// command line pass the same list they use for masking, so the two cannot drift apart.
    pub fn new(is_secret_name: impl Fn(&str) -> bool + Send + Sync + 'static) -> Self {
        Self {
            is_secret_name: Box::new(is_secret_name),
            known: vec![],
            custom: vec![],
            shapes: shapes::Index::new(),
        }
    }

    #[must_use]
    pub fn known(mut self, values: impl IntoIterator<Item = String>) -> Self {
        let values = values
            .into_iter()
            .filter(|value| value.chars().count() >= SHORTEST_KNOWN && !benign::is_benign(value));
        self.known.extend(values);
        self.known.sort_by_key(|value| Reverse(value.len()));
        self.known.dedup();
        self
    }

    // A broken pattern is skipped: it was already checked when saved.
    #[must_use]
    pub fn custom(mut self, patterns: &[CustomPattern]) -> Self {
        let enabled = patterns.iter().filter(|pattern| pattern.enabled);
        self.custom
            .extend(enabled.filter_map(|pattern| custom::Compiled::new(pattern).ok()));
        self
    }

    /// Suspicious spots, in text order and without overlaps.
    pub fn scan(&self, text: &str, context: Context<'_>) -> Vec<Finding> {
        let mut found = vec![];
        self.shapes.find(text, &mut found);
        fields::find(text, context, &*self.is_secret_name, &mut found);
        for pattern in &self.custom {
            pattern.find(text, &mut found);
        }
        self.settle(text, found)
    }

    /// Examine a file as raw text when the fields written in it are known, in the same order: nothing in
    /// `value: abc` says which header it belongs to.
    pub fn scan_with_fields<'a>(
        &self,
        text: &str,
        fields: impl IntoIterator<Item = NamedField<'a>>,
    ) -> Vec<Found<'a>> {
        let mut found: Vec<Found<'a>> = vec![];
        let mut after = 0;
        for field in fields.into_iter().filter(|field| !field.value.is_empty()) {
            let start = text[after..].find(field.value).map(|at| after + at);
            for mut finding in self.scan(field.value, Context::Field(field.name)) {
                let value = field.value[finding.range.clone()].to_owned();
                finding.range = match start {
                    Some(start) => start + finding.range.start..start + finding.range.end,
                    // The file writes it with escapes, so all that is known is that it comes after this point.
                    None => after..after,
                };
                found.push(Found {
                    field: Some(field),
                    value,
                    finding,
                });
            }
            after = start.map_or(after, |start| start + field.value.len());
        }
        let rest = self.scan(text, Context::Text).into_iter().filter(|one| {
            !found.iter().any(|other| {
                let other = &other.finding.range;
                other.start < one.range.end && one.range.start < other.end
            })
        });
        let rest: Vec<_> = rest
            .map(|finding| Found {
                field: None,
                value: text[finding.range.clone()].to_owned(),
                finding,
            })
            .collect();
        found.extend(rest);
        found.sort_by_key(|one| one.finding.range.start);
        found
    }

    /// Drop overlapping spots, and raise the confidence of one that matches a known value.
    fn settle(&self, text: &str, mut found: Vec<Candidate>) -> Vec<Finding> {
        let known = self.known_in(text);
        found.extend(
            known
                .iter()
                .map(|range| Candidate::new(rule::KNOWN, Confidence::Certain, range.clone())),
        );
        found.retain(|one| !one.range.is_empty());
        if found.is_empty() {
            return vec![];
        }
        found.sort_by_key(|one| (Reverse((one.rank(), one.range.len())), one.range.start));
        // Kept spots do not overlap, so only the one right before the end needs checking.
        let mut kept = BTreeMap::<usize, Candidate>::new();
        for one in found {
            let before = kept.range(..one.range.end).next_back();
            if before.is_none_or(|(_, other)| other.range.end <= one.range.start) {
                kept.insert(one.range.start, one);
            }
        }
        let finish = |mut one: Candidate| {
            let next = known.partition_point(|range| range.end <= one.range.start);
            if known
                .get(next)
                .is_some_and(|range| range.start < one.range.end)
            {
                one.confidence = Confidence::Certain;
            }
            Finding {
                masked: mask::mask(one.rule, &text[one.range.clone()]),
                rule: one.rule,
                label: one.label,
                confidence: one.confidence,
                range: one.range,
            }
        };
        kept.into_values().map(finish).collect()
    }

    /// Where a known value is written, in order and without overlaps.
    fn known_in(&self, text: &str) -> Vec<Range<usize>> {
        let mut places: Vec<Range<usize>> = self
            .known
            .iter()
            .flat_map(|value| text.match_indices(value.as_str()))
            .map(|(start, value)| start..start + value.len())
            .filter(|range| stands_apart(text, range))
            .collect();
        places.sort_by_key(|range| (range.start, Reverse(range.end)));
        let mut end = 0;
        places.retain(|range| {
            let is_apart = range.start >= end;
            if is_apart {
                end = range.end;
            }
            is_apart
        });
        places
    }
}

#[cfg(test)]
mod tests;
