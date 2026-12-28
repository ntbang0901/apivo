//! What goes between double braces beyond a plain name: `{{key | sha256 | hex}}`, `{{?OTP code}}`,
//! `{{$file('./key.txt')}}`, `{{$response('Sign in', '$.token')}}`.
//!
//! This only reads and computes; it opens no file and sends nothing. That goes through [`Context`].

mod date;
mod functions;
mod parse;
mod question;

use std::ops::Range;

pub use functions::{FUNCTIONS, Function};
pub use question::Question;

/// A parsed expression: where to get the value and which functions to pass it through.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expression {
    pub source: Source,
    pub calls: Vec<Call>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// The name of another variable, including `$guid` and `env:NAME`.
    Variable(String),
    Question(Question),
    /// The path of a file.
    File(String),
    Response(ResponseRef),
}

/// Points at a part of another request's response.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ResponseRef {
    /// The name or ID of the request. The picker in the app writes `Name #start-of-ID`.
    pub request: String,
    /// A JSONPath, `header:Name`, or empty for the whole body.
    pub path: String,
    pub resend: Resend,
}

/// When to send that request by itself to get a response.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Resend {
    #[default]
    Never,
    /// When there is no response yet.
    Missing,
    /// When there is none, or the existing one is older than this many seconds.
    Older(u64),
    Always,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    pub function: &'static Function,
    pub args: Vec<Argument>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Argument {
    Text(String),
    /// The name of a variable.
    Variable(String),
}

/// Where an expression gets values.
pub trait Context {
    /// The value of a variable after all nested variables are replaced. `None` when missing.
    fn variable(&self, name: &str) -> Option<String>;
    fn answer(&self, question: &Question) -> Option<String>;
    fn file(&self, path: &str) -> Result<Vec<u8>, String>;
    /// `Ok(None)` while the response is still being fetched.
    fn response(&self, wanted: &ResponseRef) -> Result<Option<String>, String>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Value(String),
    /// A variable or a response is missing, so nothing can be computed yet.
    Missing,
    Failed(String),
}

impl Expression {
    /// `None` when this is an ordinary variable name. `Err` when it is clearly an expression but written wrong.
    pub fn parse(text: &str) -> Option<Result<Self, String>> {
        parse::expression(text)
    }

    pub fn evaluate(&self, context: &dyn Context) -> Outcome {
        match self.compute(context) {
            Ok(Some(value)) => Outcome::Value(value),
            Ok(None) => Outcome::Missing,
            Err(reason) => Outcome::Failed(reason),
        }
    }

    fn compute(&self, context: &dyn Context) -> Result<Option<String>, String> {
        let value = match &self.source {
            Source::Variable(name) => context.variable(name).map(Data::text),
            Source::Question(question) => context.answer(question).map(Data::text),
            Source::File(path) => Some(Data::bytes(context.file(path)?)),
            Source::Response(wanted) => context.response(wanted)?.map(Data::text),
        };
        let Some(mut value) = value else {
            return Ok(None);
        };
        for call in &self.calls {
            let mut args = vec![];
            for arg in &call.args {
                match arg {
                    Argument::Text(text) => args.push(text.clone()),
                    Argument::Variable(name) => match context.variable(name) {
                        Some(value) => args.push(value),
                        None => return Ok(None),
                    },
                }
            }
            value = (call.function.run)(value, &args).map_err(|reason| {
                format!("the function {} failed: {reason}", call.function.name)
            })?;
        }
        value.into_text().map(Some)
    }

    /// The names of the variables the expression reads.
    pub fn variables(&self) -> impl Iterator<Item = &str> {
        let source = match &self.source {
            Source::Variable(name) => Some(name.as_str()),
            _ => None,
        };
        let args = self.calls.iter().flat_map(|call| &call.args);
        source.into_iter().chain(args.filter_map(|arg| match arg {
            Argument::Variable(name) => Some(name.as_str()),
            Argument::Text(_) => None,
        }))
    }
}

/// The places between the double braces that refer to the variable `name`, in bytes: the whole text when it is a
/// plain name, or each name inside an expression.
pub fn uses_of(text: &str, name: &str) -> Vec<Range<usize>> {
    if text == name {
        let whole = 0..text.len();
        return vec![whole];
    }
    match Expression::parse(text) {
        Some(Ok(expression)) if expression.variables().any(|used| used == name) => {
            parse::names(text, name)
        }
        _ => vec![],
    }
}

/// Whether the text between the double braces uses syntax only this app understands.
pub fn is_extended(name: &str) -> bool {
    matches!(Expression::parse(name), Some(Ok(_)))
}

/// The value passing through the functions. Hashes produce raw bytes, so `| hex` and `| base64` give the familiar result.
#[derive(Clone, Debug)]
pub struct Data {
    bytes: Vec<u8>,
    /// A hash result: shown as hex when no function turns it into text.
    digest: bool,
}

impl Data {
    fn text(text: String) -> Self {
        Self::bytes(text.into_bytes())
    }

    fn bytes(bytes: Vec<u8>) -> Self {
        Self {
            bytes,
            digest: false,
        }
    }

    fn digest(bytes: &[u8]) -> Self {
        Self {
            bytes: bytes.to_vec(),
            digest: true,
        }
    }

    fn into_text(self) -> Result<String, String> {
        if self.digest {
            return Ok(functions::hex(&self.bytes));
        }
        String::from_utf8(self.bytes)
            .map_err(|_| "the data is not text; add | base64 or | hex to write it out".to_owned())
    }
}
