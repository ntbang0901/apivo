//! The user's own patterns: a named regular expression.

use std::{
    ops::Range,
    time::{Duration, Instant},
};

use s1post_inspect::find::{Finder, Query};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Candidate, Confidence, rule::CUSTOM};

/// Key of these patterns in the machine's state store, written by the app and read by the command line.
pub const PATTERNS_KEY: &str = "scanPatterns";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CustomPattern {
    pub id: String,
    pub name: String,
    /// The secret is the first capture group, or the whole match without one.
    pub regex: String,
    pub enabled: bool,
}

/// Why a pattern cannot be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PatternProblem {
    /// The explanation and where it went wrong, in characters from 0.
    Syntax(String, usize),
    /// Matches everyday text too, so it would be reported everywhere.
    TooBroad,
    Slow,
}

impl std::fmt::Display for PatternProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Syntax(message, at) => write!(f, "{message} (character {})", at + 1),
            Self::TooBroad => {
                f.write_str("the pattern matches ordinary text, so it would flag almost everything")
            }
            Self::Slow => f.write_str("the pattern is too slow on long text"),
        }
    }
}

/// Ordinary text of a request. A pattern that matches here is too broad.
const ORDINARY: &str =
    "GET /users HTTP/1.1\nAccept: application/json\n{\"name\": \"An\", \"age\": 30}";
/// Text that easily makes an expression backtrack.
const HARD: [(&str, &str); 3] = [("a", "!"), ("a1-", "?"), ("ab ", "#")];
const HARD_LENGTH: usize = 4000;
const SLOW: Duration = Duration::from_millis(500);

pub(crate) struct Compiled {
    name: String,
    finder: Finder,
}

impl Compiled {
    pub fn new(pattern: &CustomPattern) -> Result<Self, PatternProblem> {
        let query = Query {
            text: pattern.regex.clone(),
            case: true,
            marks: true,
            word: false,
            regex: true,
        };
        let finder =
            Finder::new(&query).map_err(|error| PatternProblem::Syntax(error.message, error.at))?;
        Ok(Self {
            name: pattern.name.clone(),
            finder,
        })
    }

    pub fn find(&self, text: &str, found: &mut Vec<Candidate>) {
        // Skip a chunk that makes the pattern backtrack too long.
        let Ok(hits) = self.finder.find(text) else {
            return;
        };
        found.extend(hits.into_iter().map(|hit| {
            let group = hit.groups.into_iter().next().flatten();
            let range = group.filter(|group| !group.is_empty()).unwrap_or(hit.range);
            Candidate {
                label: self.name.clone(),
                ..Candidate::new(CUSTOM, Confidence::High, range)
            }
        }));
    }
}

impl CustomPattern {
    /// Where this pattern matches in a piece of text, to try it before turning it on.
    pub fn matches(&self, text: &str) -> Result<Vec<Range<usize>>, PatternProblem> {
        let mut found = vec![];
        Compiled::new(self)?.find(text, &mut found);
        Ok(found.into_iter().map(|one| one.range).collect())
    }

    /// Checked before saving: valid, not too broad, not too slow.
    pub fn check(&self) -> Result<(), PatternProblem> {
        let compiled = Compiled::new(self)?;
        let matches = |text: &str| compiled.finder.find(text).map(|hits| !hits.is_empty());
        let started = Instant::now();
        for (piece, end) in HARD {
            let text = piece.repeat(HARD_LENGTH / piece.len()) + end;
            matches(&text).map_err(|_| PatternProblem::Slow)?;
            if started.elapsed() > SLOW {
                return Err(PatternProblem::Slow);
            }
        }
        if matches(ORDINARY).map_err(|_| PatternProblem::Slow)? {
            return Err(PatternProblem::TooBroad);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pattern(regex: &str) -> CustomPattern {
        CustomPattern {
            id: "1".into(),
            name: "Khóa nội bộ".into(),
            regex: regex.into(),
            enabled: true,
        }
    }

    #[test]
    fn patterns_that_would_hurt_are_refused_with_a_reason() {
        assert!(pattern("ACME-[0-9a-f]{12}").check().is_ok());
        assert!(pattern("acme_key=(\\w{16,})").check().is_ok());
        assert!(matches!(
            pattern("ACME-(").check(),
            Err(PatternProblem::Syntax(..))
        ));
        assert_eq!(pattern("\\w+").check(), Err(PatternProblem::TooBroad));
        assert_eq!(pattern("(a+)+\\1$").check(), Err(PatternProblem::Slow));
    }
}
