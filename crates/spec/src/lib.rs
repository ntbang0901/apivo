//! Đọc tài liệu mô tả API rồi dựng thành collection.

mod collection;
#[cfg(test)]
mod corpus;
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

use s1post_exchange::Format;

pub use operations::{ApiOperation, ApiReply, Described, operations};

use format::{OpenApi, Raml, Swagger};

/// Các định dạng đọc được, cái cụ thể đứng trước cái chung chung.
pub fn formats() -> &'static [&'static dyn Format] {
    &[&OpenApi, &Swagger, &Raml, &wsdl::Wsdl, &wadl::Wadl]
}
