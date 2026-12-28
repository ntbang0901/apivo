//! Answers with the examples saved in the collection.

pub(crate) mod body;
mod book;
pub(crate) mod path;
mod score;

pub(crate) use book::{Book, Example, example, paths, rows};
pub use book::{EndpointView, ExampleView};
pub use score::Candidate;
pub(crate) use score::{Found, choose};
