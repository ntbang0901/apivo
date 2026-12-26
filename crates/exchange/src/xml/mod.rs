//! Đọc XML thành một cây nhỏ cho các định dạng dựa trên XML: WSDL, XSD, WADL, SoapUI, JMeter.
//!
//! File của người lạ không được sai app đọc file hay gọi mạng: DTD bị bỏ qua, thực thể tự định nghĩa
//! bị từ chối.

mod element;
mod parse;
#[cfg(test)]
mod tests;

pub use element::{Element, Node};
pub use parse::{Document, parse, root};
