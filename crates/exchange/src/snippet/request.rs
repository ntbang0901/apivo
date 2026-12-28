use std::path::Path;

use percent_encoding::percent_decode_str;

pub(super) const FORM: &str = "application/x-www-form-urlencoded";

/// A request in a form every language can write, without the headers every library handles itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SnippetRequest {
    pub method: String,
    /// Already encoded, without name and password.
    pub url: String,
    /// In send order, names may repeat. A multipart body carries no `Content-Type`, because the
    /// library sets the boundary.
    pub headers: Vec<(String, String)>,
    pub body: SnippetBody,
    /// Only present when the target's library can do this type itself.
    pub login: Option<Login>,
    pub follow_redirects: bool,
    /// Milliseconds, 0 is unlimited.
    pub timeout_ms: u32,
    pub verify_tls: bool,
    pub http2: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum SnippetBody {
    #[default]
    None,
    Text(String),
    /// Names and values not yet encoded.
    Form(Vec<(String, String)>),
    Multipart(Vec<SnippetPart>),
    /// Path of a file sent as is.
    File(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct SnippetPart {
    pub name: String,
    pub content: PartContent,
    pub content_type: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PartContent {
    Text(String),
    File {
        path: String,
        name: String,
        /// Content type guessed from the file extension rather than set by the user.
        guessed: bool,
    },
}

/// Name and password for the library to authenticate with. `params` uses the names of the collection file.
#[derive(Clone, Debug, PartialEq)]
pub struct Login {
    pub kind: String,
    pub params: Vec<(String, String)>,
}

impl Login {
    /// Read the `name:password` part before the `@` of the URL, which is percent-encoded.
    pub fn from_url(auth: &str) -> Self {
        let (user, password) = auth.split_once(':').unwrap_or((auth, ""));
        let decode = |text| percent_decode_str(text).decode_utf8_lossy().into_owned();
        Self {
            kind: "basic".into(),
            params: vec![
                ("username".into(), decode(user)),
                ("password".into(), decode(password)),
            ],
        }
    }

    /// Empty when there is none.
    pub fn get(&self, name: &str) -> &str {
        let mut params = self.params.iter();
        params
            .find(|(own, _)| own == name)
            .map_or("", |(_, value)| value)
    }

    pub(super) fn is(&self, kind: &str) -> bool {
        self.kind == kind
    }

    /// curl's `name:password` form. For AWS it is the access key and secret key.
    pub(super) fn pair(&self) -> String {
        match self.kind.as_str() {
            "awsv4" => format!("{}:{}", self.get("accessKey"), self.get("secretKey")),
            _ => format!("{}:{}", self.user(), self.get("password")),
        }
    }

    /// User name, with the domain for NTLM.
    pub(super) fn user(&self) -> String {
        match self.get("domain") {
            "" => self.get("username").to_owned(),
            domain => format!("{domain}\\{}", self.get("username")),
        }
    }

    pub(super) fn password(&self) -> &str {
        self.get("password")
    }

    /// curl's `provider:service provider:region:service` argument.
    pub(super) fn aws_scope(&self) -> String {
        let or = |name, default: &str| match self.get(name) {
            "" => default.to_owned(),
            value => value.to_owned(),
        };
        let region = or("region", "us-east-1");
        let service = or("service", "execute-api");
        format!("aws:amz:{region}:{service}")
    }
}

impl SnippetPart {
    pub(super) fn is_custom(&self) -> bool {
        match &self.content {
            PartContent::Text(_) => self.content_type.is_some(),
            PartContent::File {
                path,
                name,
                guessed,
            } => !guessed || name != file_name(path),
        }
    }

    pub(super) fn is_file(&self) -> bool {
        matches!(self.content, PartContent::File { .. })
    }

    /// Field name, and file name if any.
    pub(super) fn names(&self) -> impl Iterator<Item = &str> {
        let file = match &self.content {
            PartContent::File { name, .. } => Some(name.as_str()),
            PartContent::Text(_) => None,
        };
        std::iter::once(self.name.as_str()).chain(file)
    }

    pub(super) fn has_ascii_names(&self) -> bool {
        self.names().all(str::is_ascii)
    }
}

pub(super) fn file_name(path: &str) -> &str {
    let name = Path::new(path).file_name();
    name.and_then(|name| name.to_str()).unwrap_or(path)
}

impl SnippetRequest {
    pub(super) fn is(&self, method: &str) -> bool {
        self.method == method
    }

    pub(super) fn timeout_seconds(&self) -> f64 {
        f64::from(self.timeout_ms) / 1000.0
    }

    pub(super) fn has_body(&self) -> bool {
        self.body != SnippetBody::None
    }

    pub(super) fn header(&self, name: &str) -> Option<&str> {
        let mut headers = self.headers.iter();
        headers
            .find(|(own, _)| own.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// Headers except `Content-Type`, for libraries that require the content type next to the body.
    pub(super) fn headers_but_type(&self) -> impl Iterator<Item = &(String, String)> {
        let headers = self.headers.iter();
        headers.filter(|(name, _)| !name.eq_ignore_ascii_case("content-type"))
    }

    pub(super) fn login(&self, kind: &str) -> Option<&Login> {
        self.login.as_ref().filter(|login| login.is(kind))
    }

    pub(super) fn parts(&self) -> &[SnippetPart] {
        match &self.body {
            SnippetBody::Multipart(parts) => parts,
            _ => &[],
        }
    }

    pub(super) fn has_files(&self) -> bool {
        matches!(self.body, SnippetBody::File(_)) || self.parts().iter().any(SnippetPart::is_file)
    }

    /// Libraries that sign AWS themselves but have no place for a temporary token, and sign this header too.
    pub(super) fn add_session_token(&mut self) {
        let token = self
            .login("awsv4")
            .map(|login| login.get("sessionToken").to_owned());
        if let Some(token) = token.filter(|token| !token.is_empty()) {
            self.headers.push(("X-Amz-Security-Token".into(), token));
        }
    }

    pub(super) fn drop_plain_form_type(&mut self) {
        if matches!(self.body, SnippetBody::Form(_)) {
            self.headers.retain(|(name, value)| {
                !name.eq_ignore_ascii_case("content-type") || value != FORM
            });
        }
    }

    /// Under RFC 9110 two headers of one name mean one header joined with commas. `Cookie` is joined
    /// with semicolons.
    pub(super) fn join_headers(&mut self) {
        let mut joined: Vec<(String, String)> = vec![];
        for (name, value) in std::mem::take(&mut self.headers) {
            let known = joined
                .iter_mut()
                .find(|(own, _)| own.eq_ignore_ascii_case(&name));
            match known {
                Some((own, values)) => {
                    let cookies = own.eq_ignore_ascii_case("cookie");
                    *values += if cookies { "; " } else { ", " };
                    *values += &value;
                }
                None => joined.push((name, value)),
            }
        }
        self.headers = joined;
    }
}
