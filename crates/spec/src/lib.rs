//! Read API description documents and build collections from them.

mod collection;
#[cfg(test)]
mod corpus;
pub mod drift;
mod files;
mod format;
#[cfg(test)]
mod fuzz;
mod model;
mod openapi;
mod operations;
mod raml;
mod read;
mod refs;
mod schema;
#[cfg(test)]
mod testing;
mod wadl;
mod wsdl;
mod xsd;

use apivo_exchange::Format;

pub use format::fingerprint;
pub use operations::{ApiOperation, ApiReply, Described, operations};

use format::{OpenApi, Raml, Swagger};

/// Supported formats, the specific ones before the general ones.
pub fn formats() -> &'static [&'static dyn Format] {
    &[&OpenApi, &Swagger, &Raml, &wsdl::Wsdl, &wadl::Wadl]
}
