//! Mô hình chung cho mọi đời đặc tả. Nó chỉ nói API có gì, không biết sẽ được dùng để làm gì.

use crate::{
    files::Issue,
    read::{At, Node},
};

/// Một API đọc từ đặc tả. Chữ và schema đều mượn từ các file đã đọc.
#[derive(Default)]
pub struct Api<'a> {
    pub title: &'a str,
    pub version: &'a str,
    /// Markdown.
    pub description: &'a str,
    pub docs: Option<Link<'a>>,
    pub terms: &'a str,
    pub contact: Option<Contact<'a>>,
    pub license: Option<Link<'a>>,
    pub servers: Vec<Server<'a>>,
    pub tags: Vec<Tag<'a>>,
    pub operations: Vec<Operation<'a>>,
    /// Những lời gọi mà chính API này gửi tới nơi khác.
    pub webhooks: Vec<Operation<'a>>,
    pub schemes: Vec<NamedScheme<'a>>,
    /// Trống là đặc tả không nói gì.
    pub security: Option<Security<'a>>,
    /// Chỗ hỏng không thuộc operation nào.
    pub issues: Vec<Issue>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link<'a> {
    pub url: &'a str,
    /// Trống khi không có chữ nào ngoài địa chỉ.
    pub text: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Contact<'a> {
    pub name: &'a str,
    pub url: &'a str,
    pub email: &'a str,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Server<'a> {
    /// Có thể còn `{tên}` của các biến, và có thể là địa chỉ tương đối.
    pub url: String,
    pub name: &'a str,
    pub description: &'a str,
    pub variables: Vec<ServerVariable<'a>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerVariable<'a> {
    pub name: &'a str,
    pub value: &'a str,
    pub choices: Vec<&'a str>,
    pub description: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag<'a> {
    pub name: &'a str,
    /// Tên để hiện, khi khác với tên dùng để gắn vào operation.
    pub title: &'a str,
    pub description: &'a str,
    pub docs: Option<Link<'a>>,
    pub parent: Option<&'a str>,
}

/// Các cách xác thực được chấp nhận, mỗi cách có thể đòi nhiều thứ cùng lúc. Trống là không cần.
pub type Security<'a> = Vec<Vec<Need<'a>>>;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Need<'a> {
    pub scheme: &'a str,
    pub scopes: Vec<&'a str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedScheme<'a> {
    pub name: &'a str,
    /// Hay nói phải lấy khóa hay token ở đâu.
    pub description: &'a str,
    pub kind: Scheme<'a>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scheme<'a> {
    Basic,
    Bearer,
    Digest,
    /// Kiểu khác của header `Authorization`, ví dụ `DPoP`.
    Http(&'a str),
    ApiKey {
        name: &'a str,
        place: Place,
    },
    OAuth(Vec<Flow<'a>>),
    OAuth1,
    OpenId {
        url: &'a str,
    },
    ClientCertificate,
    Unknown(&'a str),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flow<'a> {
    pub kind: FlowKind,
    pub auth_url: &'a str,
    pub device_url: &'a str,
    pub token_url: &'a str,
    pub refresh_url: &'a str,
    pub scopes: Vec<&'a str>,
}

/// Đứng trước là cách nên dùng hơn khi có nhiều cách.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FlowKind {
    AuthorizationCode,
    ClientCredentials,
    Password,
    Implicit,
    Device,
}

#[derive(Clone, Debug, Default)]
pub struct Operation<'a> {
    pub method: String,
    /// Còn nguyên `{tên}`. Với webhook là tên của nó, với callback là biểu thức chỉ nơi nhận.
    pub path: &'a str,
    pub id: &'a str,
    pub summary: &'a str,
    pub description: &'a str,
    pub docs: Option<Link<'a>>,
    pub tags: Vec<&'a str>,
    pub is_deprecated: bool,
    pub params: Vec<Param<'a>>,
    pub body: Option<Body<'a>>,
    pub responses: Vec<Response<'a>>,
    /// `None` là theo cách chung của cả API.
    pub security: Option<Security<'a>>,
    /// Trống là dùng server chung.
    pub servers: Vec<Server<'a>>,
    pub callbacks: Vec<Operation<'a>>,
    /// Những phần của operation đã bị bỏ vì hỏng.
    pub issues: Vec<Issue>,
    pub at: At,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Path,
    Query,
    Header,
    Cookie,
    /// Cả phần sau dấu `?` là một giá trị.
    QueryString,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Simple,
    Label,
    Matrix,
    Form,
    Spaces,
    Pipes,
    Tabs,
    DeepObject,
}

#[derive(Clone, Debug)]
pub struct Param<'a> {
    pub name: &'a str,
    pub place: Place,
    pub is_required: bool,
    pub is_deprecated: bool,
    pub description: &'a str,
    pub style: Style,
    /// Mỗi phần tử của mảng hay mỗi trường của object đứng riêng.
    pub explodes: bool,
    /// Có thì giá trị được viết theo kiểu nội dung này, ví dụ JSON, thay cho `style`.
    pub media: Option<&'a str>,
    pub schema: Option<&'a Node>,
    pub examples: Vec<Example<'a>>,
}

#[derive(Clone, Debug, Default)]
pub struct Body<'a> {
    pub description: &'a str,
    pub contents: Vec<Content<'a>>,
}

/// Một cách viết nội dung của body hay response.
#[derive(Clone, Debug, Default)]
pub struct Content<'a> {
    pub media: &'a str,
    pub schema: Option<&'a Node>,
    pub examples: Vec<Example<'a>>,
    /// Các ô của form khi đặc tả khai từng ô thay vì khai một object.
    pub fields: Vec<Param<'a>>,
    pub encodings: Vec<(&'a str, Encoding<'a>)>,
}

/// Cách viết một ô của form.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Encoding<'a> {
    pub media: Option<&'a str>,
    pub style: Option<Style>,
    pub explodes: Option<bool>,
}

#[derive(Clone, Debug)]
pub struct Response<'a> {
    /// `200`, `2XX` hoặc `default`.
    pub status: &'a str,
    pub description: &'a str,
    pub headers: Vec<Param<'a>>,
    pub contents: Vec<Content<'a>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Example<'a> {
    /// Trống khi ví dụ không có tên.
    pub name: &'a str,
    pub summary: &'a str,
    pub value: ExampleValue<'a>,
}

#[derive(Clone, Copy, Debug)]
pub enum ExampleValue<'a> {
    Data(&'a Node),
    /// Nguyên văn của nội dung gửi đi hay nhận về.
    Raw(&'a str),
}

impl PartialEq for ExampleValue<'_> {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Data(a), Self::Data(b)) => std::ptr::eq(*a, *b),
            (Self::Raw(a), Self::Raw(b)) => a == b,
            _ => false,
        }
    }
}

impl Eq for ExampleValue<'_> {}

impl<'a> Example<'a> {
    pub fn data(node: &'a Node) -> Self {
        Self {
            name: "",
            summary: "",
            value: ExampleValue::Data(node),
        }
    }
}

impl Content<'_> {
    /// Phần chính của kiểu nội dung, chữ thường, không kèm `; charset=…`.
    pub fn kind(&self) -> String {
        essence(self.media)
    }
}

pub fn essence(media: &str) -> String {
    let kind = media.split(';').next().unwrap_or_default();
    kind.trim().to_ascii_lowercase()
}

pub fn is_json(kind: &str) -> bool {
    kind.ends_with("/json") || kind.ends_with("+json") || kind == "text/json"
}

pub fn is_xml(kind: &str) -> bool {
    kind.ends_with("/xml") || kind.ends_with("+xml")
}
