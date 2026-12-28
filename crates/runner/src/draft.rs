use base64::{Engine, engine::general_purpose::STANDARD};
use percent_encoding::percent_decode_str;
use s1post_core::{Headers, Request, WireUrl};
use s1post_model::{RequestDef, UrlError};

use crate::{
    files::{FileAccess, FileError},
    payload::{Payload, Place},
    settings::RequestSettings,
};

const CONTENT_TYPE: &str = "Content-Type";

/// Methods that usually have no body. The body is dropped unless the user asks to keep it.
const WITHOUT_BODY: [&str; 5] = ["GET", "HEAD", "COPY", "PURGE", "UNLOCK"];

#[derive(Debug, thiserror::Error)]
pub enum DraftError {
    #[error(transparent)]
    Url(#[from] UrlError),
    #[error(transparent)]
    File(#[from] FileError),
}

/// A substituted request, still to be signed and given its generated headers.
pub(crate) struct Draft {
    request: Request,
    place: Option<Place>,
    hidden: Vec<String>,
    /// Notes raised while building the body.
    pub notes: Vec<String>,
}

/// The generated headers that come from app settings.
#[derive(Clone, Debug)]
pub(crate) struct Identity {
    pub user_agent: String,
    /// Name of the header that gets a random ID per request, such as `X-Request-Id`.
    pub request_id_header: Option<String>,
}

impl Draft {
    pub fn new(
        def: &RequestDef,
        settings: &RequestSettings,
        files: &FileAccess,
    ) -> Result<Self, DraftError> {
        let method = match def.method.trim() {
            "" => "GET".to_owned(),
            method => method.to_ascii_uppercase(),
        };
        let mut headers = typed_headers(def);
        let payload = match &def.body {
            Some(body) if sends_body(&method, settings) => {
                Payload::build(body, headers.get(CONTENT_TYPE), files)?
            }
            _ => Payload::default(),
        };
        let hidden = settings.send.hidden_headers.clone();
        let mut place = None;
        // Turning off the automatic header is how the user sends exactly what they typed.
        let wanted = !hidden.iter().any(|name| name == "content-type");
        if let Some(kind) = payload.content_type.filter(|_| wanted) {
            let typed = headers
                .iter()
                .find(|h| h.name.eq_ignore_ascii_case(CONTENT_TYPE));
            if let Some(name) = typed.map(|header| header.name.clone()) {
                // Only the value changes: the header name stays as typed.
                headers.set(name, kind.value);
            } else {
                // Always added before signing, because some schemes need the body type.
                headers.push(CONTENT_TYPE, kind.value);
                place = Some(kind.place);
            }
        }
        Ok(Self {
            request: Request {
                method,
                url: def.url.to_wire(settings.encoding)?,
                headers,
                body: payload.body,
            },
            place,
            hidden,
            notes: payload.notes,
        })
    }

    /// A fresh copy to sign. Digest and NTLM sign repeatedly, always from the original.
    pub fn unsigned(&self) -> Request {
        self.request.clone()
    }

    /// Adds the generated headers after signing, in the established order.
    pub fn finish(&self, request: &mut Request, identity: &Identity) {
        let late_type = self.take_late_type(&mut request.headers);
        let type_at = |place| late_type.clone().filter(|_| self.place == Some(place));
        let length = (self.place == Some(Place::AfterLength)).then(|| request.body.len());
        let host = request.url.host_header();
        let from_url = basic_from_url(&request.url);
        let mut add = |name: &str, value: Option<String>| {
            let hidden = self.hidden.iter().any(|h| h.eq_ignore_ascii_case(name));
            if let Some(value) = value.filter(|_| !hidden && !request.headers.contains(name)) {
                request.headers.push(name, value);
            }
        };
        add(CONTENT_TYPE, type_at(Place::AfterSignature));
        add("User-Agent", Some(identity.user_agent.clone()));
        add("Accept", Some("*/*".to_owned()));
        add("Cache-Control", Some("no-cache".to_owned()));
        if let Some(name) = &identity.request_id_header {
            add(name, s1post_dynamic::generate("$guid"));
        }
        add("Host", Some(host));
        add("Accept-Encoding", Some("gzip, deflate, br".to_owned()));
        add("Connection", Some("keep-alive".to_owned()));
        add(CONTENT_TYPE, type_at(Place::Last));
        add("Authorization", from_url);
        add("Content-Length", length.map(|length| length.to_string()));
        add(CONTENT_TYPE, type_at(Place::AfterLength));
    }

    /// Header order for a resend after signing, from what was sent: the old order is kept, with only the
    /// new signature and a form's `Content-Type` moved to the end.
    pub fn order_after(&self, sent: &Headers) -> Vec<String> {
        let moves = |name: &str| {
            name.eq_ignore_ascii_case("Authorization")
                || self.place == Some(Place::Last) && name.eq_ignore_ascii_case(CONTENT_TYPE)
        };
        let names = sent.iter().map(|header| header.name.clone());
        names.filter(|name| !moves(name)).collect()
    }

    fn take_late_type(&self, headers: &mut Headers) -> Option<String> {
        if matches!(self.place, None | Some(Place::BeforeSignature)) {
            return None;
        }
        let value = headers.get(CONTENT_TYPE)?.to_owned();
        headers.remove(CONTENT_TYPE);
        Some(value)
    }
}

pub(crate) fn sends_body(method: &str, settings: &RequestSettings) -> bool {
    settings.keep_body || !WITHOUT_BODY.contains(&method)
}

fn typed_headers(def: &RequestDef) -> Headers {
    def.headers
        .iter()
        .filter(|header| !header.disabled && !header.key.trim().is_empty())
        .map(|header| {
            let value = header.value.clone().unwrap_or_default();
            (header.key.trim().to_owned(), value)
        })
        .collect()
}

/// `http://user:password@host` means Basic auth.
fn basic_from_url(url: &WireUrl) -> Option<String> {
    let decode = |text: &str| percent_decode_str(text).collect::<Vec<u8>>();
    let mut pair = decode(url.username.as_deref()?);
    pair.push(b':');
    pair.extend(decode(url.password.as_deref().unwrap_or_default()));
    Some(format!("Basic {}", STANDARD.encode(pair)))
}

#[cfg(test)]
mod tests;
