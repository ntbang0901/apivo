//! Reads and reformats text content without changing its meaning.

pub mod charset;
pub mod csv;
pub mod diff;
pub mod find;
mod guard;
pub mod jq;
pub mod json;
pub mod jsonpath;
pub mod mp4;
pub mod msgpack;
pub mod payload;
pub mod shape;
pub mod sse;
pub mod table;
pub mod xml;

/// Stop indenting past this depth: a few hundred KB of opening brackets or tags would otherwise blow up to
/// gigabytes of whitespace.
const DEEPEST_INDENT: usize = 100;

/// The first place that could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub message: String,
    /// Counted from 1.
    pub line: usize,
    /// Counted from 1, in characters.
    pub column: usize,
}

impl Problem {
    fn at(text: &str, at: usize, message: impl Into<String>) -> Self {
        let (line, column) = position(text, at);
        Self {
            message: message.into(),
            line,
            column,
        }
    }
}

/// Line and column of a position, counted from 1.
fn position(text: &str, at: usize) -> (usize, usize) {
    let before = &text[..at];
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().unwrap_or(before).chars().count() + 1;
    (line, column)
}

/// The result of filtering JSON with an expression.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filtered {
    pub text: String,
    pub count: usize,
    /// Where each result sits in the source, in bytes. `None` when the result is not a piece taken
    /// as is from the source.
    pub origins: Option<Origins>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origins {
    /// The whole result is one value of the source.
    One(usize),
    /// The result is a list whose elements are each a value of the source.
    List(Vec<usize>),
}

/// Why a filter expression cannot be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadExpression {
    pub message: String,
    /// Where the expression is wrong, in characters from 0.
    pub at: Option<usize>,
}

impl BadExpression {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            at: None,
        }
    }

    fn too_deep() -> Self {
        Self::new("this content is nested too deeply to be filtered")
    }

    fn at(expression: &str, byte: usize, message: impl Into<String>) -> Self {
        Self {
            at: Some(expression[..byte].chars().count()),
            ..Self::new(message)
        }
    }
}

impl From<guard::Stopped> for BadExpression {
    fn from(why: guard::Stopped) -> Self {
        use guard::Stopped;
        Self::new(match why {
            Stopped::TooLong => "this expression ran too long and was stopped; it may loop forever",
            Stopped::TooDeep => "this expression called itself too many times and was stopped",
            Stopped::TooBig => "the result was too large and was stopped; narrow the filter",
            Stopped::Broken => "running this expression failed inside the app",
        })
    }
}
