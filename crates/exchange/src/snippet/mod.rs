//! Viết một request thành code của một ngôn ngữ.
//!
//! Hàm thuần: nơi gọi đưa vào request đã dựng xong, kể cả phần xác thực. Biến còn để nguyên nằm ở dạng
//! `{{tên}}` trong chữ, và mọi chữ đều đi qua `quote` nên không phá được code.

mod c;
mod code;
mod csharp;
mod dart;
mod form;
mod go;
mod http;
mod java;
mod javascript;
mod kotlin;
mod node;
mod objective_c;
mod ocaml;
mod option;
mod php;
mod powershell;
mod python;
mod quote;
mod r;
mod request;
mod ruby;
mod rust;
mod shell;
mod swift;

use serde::Serialize;
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::{Chosen, OptionSpec};
use code::Code;
pub use request::{Login, PartContent, SnippetBody, SnippetPart, SnippetRequest};

/// Một ngôn ngữ cùng thư viện của nó.
pub struct Target {
    pub id: &'static str,
    pub language: &'static str,
    pub library: &'static str,
    /// Tên bộ tô màu của khung soạn.
    pub highlight: &'static str,
    pub options: &'static [OptionSpec],
    /// Những kiểu xác thực mà thư viện tự làm được từ tên và mật khẩu.
    pub logins: &'static [&'static str],
    lacks: &'static [Gap],
    /// Thư viện tự thêm `Content-Type` khi gửi form.
    types_forms: bool,
    /// Không gửi được hai header trùng tên, nên phải gộp thành một.
    joins_headers: bool,
    write: fn(&SnippetRequest, &Chosen, &mut Code),
}

/// Việc mà request cần nhưng thư viện không làm được, nên code sinh ra chạy khác request.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Gap {
    /// Không tự đi theo chuyển hướng.
    Redirects,
    /// Luôn đi theo chuyển hướng.
    AlwaysRedirects,
    Timeout,
    Insecure,
    Http2,
    /// Trình duyệt chỉ đọc được file do người dùng chọn.
    PickFile,
    /// Không gửi được file trong form.
    FormFiles,
    /// Không đặt được tên file và kiểu nội dung của từng phần.
    PartDetails,
    /// Không đặt được kiểu nội dung cho phần chữ.
    TextPartType,
    Method,
    /// Header chỉ nhận chữ trong bảng ASCII.
    HeaderLetters,
    /// Bỏ mất header không có giá trị.
    EmptyHeader,
    /// Trình duyệt không cho trang web tự đặt vài header, như `Cookie`.
    BrowserHeader,
    /// Bỏ hoặc từ chối body của GET và HEAD.
    BodyOfGet,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snippet {
    pub code: String,
    pub gaps: Vec<Gap>,
}

impl Target {
    /// Thư viện tự xác thực được với đúng các tham số này không. Chữ ký AWS nằm trong URL thì chỉ
    /// `s1post` làm được.
    pub fn logs_in(&self, login: &Login) -> bool {
        let known = self.logins.contains(&login.kind.as_str());
        known && (self.id == shell::s1post::TARGET.id || login.get("addAuthDataToQuery") != "true")
    }

    pub fn write(&self, request: &SnippetRequest, values: &Map<String, Value>) -> Snippet {
        let chosen = Chosen::new(self.options, values);
        let mut request = request.clone();
        option::apply(self.options, &chosen, &mut request);
        let gaps = self
            .lacks
            .iter()
            .copied()
            .filter(|gap| request.needs(*gap))
            .collect();
        if self.types_forms {
            request.drop_plain_form_type();
        }
        if self.joins_headers {
            request.join_headers();
        }
        if self.id != shell::s1post::TARGET.id {
            request.add_session_token();
        }
        let mut code = Code::new(option::indent(self.options, &chosen));
        (self.write)(&request, &chosen, &mut code);
        Snippet {
            code: code.finish(),
            gaps,
        }
    }
}

/// Xếp theo tên ngôn ngữ, thư viện hay dùng nhất của mỗi ngôn ngữ đứng trước. Các lệnh gõ trong
/// terminal đứng đầu vì ai cũng dùng được.
static TARGETS: &[&Target] = &[
    &shell::curl::TARGET,
    &shell::httpie::TARGET,
    &shell::wget::TARGET,
    &shell::s1post::TARGET,
    &c::TARGET,
    &csharp::http_client::TARGET,
    &csharp::rest_sharp::TARGET,
    &dart::http::TARGET,
    &dart::dio::TARGET,
    &go::TARGET,
    &http::TARGET,
    &java::ok_http::TARGET,
    &java::net_http::TARGET,
    &java::unirest::TARGET,
    &javascript::fetch::TARGET,
    &javascript::jquery::TARGET,
    &javascript::xhr::TARGET,
    &kotlin::TARGET,
    &node::axios::TARGET,
    &node::fetch::TARGET,
    &node::https::TARGET,
    &node::request::TARGET,
    &node::unirest::TARGET,
    &objective_c::TARGET,
    &ocaml::TARGET,
    &php::curl::TARGET,
    &php::guzzle::TARGET,
    &php::request2::TARGET,
    &php::pecl::TARGET,
    &powershell::TARGET,
    &python::requests::TARGET,
    &python::http_client::TARGET,
    &python::httpx::TARGET,
    &r::httr::TARGET,
    &r::rcurl::TARGET,
    &ruby::TARGET,
    &rust::TARGET,
    &swift::TARGET,
];

pub fn targets() -> &'static [&'static Target] {
    TARGETS
}

pub fn target(id: &str) -> Option<&'static Target> {
    targets().iter().find(|target| target.id == id).copied()
}
