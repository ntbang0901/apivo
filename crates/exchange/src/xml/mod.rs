//! Read XML into a small tree for the XML-based formats: WSDL, XSD, WADL, SoapUI, JMeter.
//!
//! A stranger's file must not make the app read files or call the network: DTDs are ignored and custom entities
//! are rejected.

mod element;
mod parse;
#[cfg(test)]
mod tests;

pub use element::{Element, Node};
pub use parse::{Document, parse, root};
