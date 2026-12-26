//! Dịch vụ SOAP rút ra từ WSDL 1.1 hoặc 2.0, trước khi dựng thành collection.

use super::policy::Policy;
use crate::xsd::Name;

#[derive(Default)]
pub struct Api {
    pub name: String,
    pub documentation: String,
    pub ports: Vec<Port>,
    /// Những chỗ đã bỏ qua.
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

/// Một địa chỉ dịch vụ cùng cách gọi nó.
pub struct Port {
    pub service: String,
    pub name: String,
    /// Hai port cùng `interface` là một dịch vụ khai hai phiên bản SOAP.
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
    /// `wsaw:Action` hay `wsam:Action` khai ở input, trống khi không khai.
    pub addressing_action: String,
    /// `rpc` thì tham số nằm trong một phần tử mang tên operation.
    pub rpc: bool,
    /// SOAP encoding: mỗi phần tử ghi thêm kiểu của nó.
    pub encoded: bool,
    pub input: Message,
    /// `None` là lời gọi một chiều.
    pub output: Option<Message>,
    pub faults: Vec<Fault>,
}

#[derive(Default)]
pub struct Message {
    /// Không gian tên của phần tử bọc ngoài khi là `rpc`.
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
