//! A SOAP service extracted from WSDL 1.1 or 2.0, before being turned into a collection.

use super::policy::Policy;
use crate::xsd::Name;

#[derive(Default)]
pub struct Api {
    pub name: String,
    pub documentation: String,
    pub ports: Vec<Port>,
    /// What was skipped.
    pub notes: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Soap {
    V11,
    V12,
}

impl Soap {
    pub fn label(self) -> &'static str {
        match self {
            Self::V11 => "1.1",
            Self::V12 => "1.2",
        }
    }

    pub fn envelope(self) -> &'static str {
        match self {
            Self::V11 => "http://schemas.xmlsoap.org/soap/envelope/",
            Self::V12 => "http://www.w3.org/2003/05/soap-envelope",
        }
    }
}

/// One service address and how to call it.
pub struct Port {
    pub service: String,
    pub name: String,
    /// Two ports with the same `interface` are one service declaring both SOAP versions.
    pub interface: Name,
    pub soap: Soap,
    pub address: String,
    pub documentation: String,
    pub policy: Policy,
    pub operations: Vec<Operation>,
}

pub struct Operation {
    pub name: String,
    pub documentation: String,
    pub action: String,
    /// `wsaw:Action` or `wsam:Action` declared on the input, empty when not declared.
    pub addressing_action: String,
    /// With `rpc` the parameters sit inside an element named after the operation.
    pub rpc: bool,
    /// SOAP encoding: every element also states its type.
    pub encoded: bool,
    pub input: Message,
    /// `None` is a one-way call.
    pub output: Option<Message>,
    pub faults: Vec<Fault>,
}

#[derive(Default)]
pub struct Message {
    /// Namespace of the wrapper element for `rpc`.
    pub namespace: String,
    pub body: Vec<Part>,
    pub headers: Vec<Part>,
}

#[derive(Clone)]
pub struct Part {
    pub name: String,
    pub content: PartContent,
}

#[derive(Clone)]
pub enum PartContent {
    Element(Name),
    Type(Name),
}

pub struct Fault {
    pub name: String,
    pub parts: Vec<Part>,
}
