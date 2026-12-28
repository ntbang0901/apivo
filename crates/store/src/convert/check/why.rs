//! Why a row of the table cannot run, in both wordings.

use super::{Wording, before};

#[derive(Debug)]
pub(super) enum Why {
    UnknownKind,
    NoComparison,
    NoExpected,
    SchemaNotObject,
    HalfRange,
    BackwardsRange { from: String, to: String },
    NotANumber(String),
    NoHeaderName,
    NoCookieName,
    NoSelector,
    NoXpath,
    NoExample,
    MissingExample(String),
    ExampleCut,
    ExampleBinary,
    VariableInJsonPath(String),
    BadJsonPath(String),
    BadXpath(String),
}

impl Why {
    pub(super) fn say(&self, wording: Wording) -> String {
        if wording == Wording::Before {
            return before::why(self);
        }
        match self {
            Why::UnknownKind => "this app version does not know that kind of check".into(),
            Why::NoComparison => "missing comparison".into(),
            Why::NoExpected => "missing expected value".into(),
            Why::SchemaNotObject => "the schema is not a JSON object".into(),
            Why::HalfRange => "the range needs both a start and an end".into(),
            Why::BackwardsRange { from, to } => {
                format!("range start {from} is greater than range end {to}")
            }
            Why::NotANumber(value) => format!("expected value “{value}” is not a number"),
            Why::NoHeaderName => "missing header name".into(),
            Why::NoCookieName => "missing cookie name".into(),
            Why::NoSelector => "missing CSS selector".into(),
            Why::NoXpath => "missing XPath".into(),
            Why::NoExample => "no example selected".into(),
            Why::MissingExample(name) => format!("this request has no example named “{name}”"),
            Why::ExampleCut => {
                "the example only keeps the start of the body, so it cannot be compared".into()
            }
            Why::ExampleBinary => {
                "the example body is binary data, so it cannot be compared".into()
            }
            Why::VariableInJsonPath(path) => {
                format!("JSONPath does not accept {{{{variables}}}}: {path}")
            }
            Why::BadJsonPath(path) => {
                format!("cannot read JSONPath {path}; write it like $.items[0].id")
            }
            Why::BadXpath(path) => format!(
                "XPath {path} uses syntax that is not supported yet; write it like //item[1]/name, \
                 //a/@href or //li[contains(., 'text')]"
            ),
        }
    }
}
