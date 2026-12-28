//! The common model for every spec generation. It only says what an API has, not how it will be used.

use crate::{
    files::Issue,
    read::{At, Node},
};

/// An API read from a spec. Text and schemas are borrowed from the files read.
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
    /// Calls this API itself sends elsewhere.
    pub webhooks: Vec<Operation<'a>>,
    pub schemes: Vec<NamedScheme<'a>>,
    /// Empty means the spec says nothing.
    pub security: Option<Security<'a>>,
    /// Problems that belong to no operation.
    pub issues: Vec<Issue>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link<'a> {
    pub url: &'a str,
    /// Empty when there is no text besides the address.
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
    /// May still hold `{name}` variables, and may be a relative address.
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
    /// Display name, when it differs from the name used to attach to operations.
    pub title: &'a str,
    pub description: &'a str,
    pub docs: Option<Link<'a>>,
    pub parent: Option<&'a str>,
}

/// Accepted auth methods, each may require several things at once. Empty means none is needed.
pub type Security<'a> = Vec<Vec<Need<'a>>>;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Need<'a> {
    pub scheme: &'a str,
    pub scopes: Vec<&'a str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedScheme<'a> {
    pub name: &'a str,
    /// Or says where to get the key or token.
    pub description: &'a str,
    pub kind: Scheme<'a>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scheme<'a> {
    Basic,
    Bearer,
    Digest,
    /// Another kind of `Authorization` header, such as `DPoP`.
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

/// Listed first is preferred when there are several.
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
    /// Still holds `{name}`. For a webhook this is its name, for a callback the expression naming the receiver.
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
    /// `None` means the method shared by the whole API.
    pub security: Option<Security<'a>>,
    /// Empty means the shared servers.
    pub servers: Vec<Server<'a>>,
    pub callbacks: Vec<Operation<'a>>,
    /// Parts of the operation dropped because they are broken.
    pub issues: Vec<Issue>,
    pub at: At,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Path,
    Query,
    Header,
    Cookie,
    /// Everything after the `?` is one value.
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
    /// Each array element or object field stands on its own.
    pub explodes: bool,
    /// When set, the value is written in this media type, such as JSON, instead of `style`.
    pub media: Option<&'a str>,
    pub schema: Option<&'a Node>,
    pub examples: Vec<Example<'a>>,
}

#[derive(Clone, Debug, Default)]
pub struct Body<'a> {
    pub description: &'a str,
    pub contents: Vec<Content<'a>>,
}

/// One media type of a body or response.
#[derive(Clone, Debug, Default)]
pub struct Content<'a> {
    pub media: &'a str,
    pub schema: Option<&'a Node>,
    pub examples: Vec<Example<'a>>,
    /// Form fields when the spec declares each field instead of one object.
    pub fields: Vec<Param<'a>>,
    pub encodings: Vec<(&'a str, Encoding<'a>)>,
}

/// How one form field is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Encoding<'a> {
    pub media: Option<&'a str>,
    pub style: Option<Style>,
    pub explodes: Option<bool>,
}

#[derive(Clone, Debug)]
pub struct Response<'a> {
    /// `200`, `2XX` or `default`.
    pub status: &'a str,
    pub description: &'a str,
    pub headers: Vec<Param<'a>>,
    pub contents: Vec<Content<'a>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Example<'a> {
    /// Empty when the example has no name.
    pub name: &'a str,
    pub summary: &'a str,
    pub value: ExampleValue<'a>,
}

#[derive(Clone, Copy, Debug)]
pub enum ExampleValue<'a> {
    Data(&'a Node),
    /// The exact content sent or received.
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
    /// Essence of the media type, lower case, without `; charset=…`.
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
