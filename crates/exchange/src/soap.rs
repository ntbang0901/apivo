//! Parts of the SOAP envelope the old tools add when sending: WS-Security and WS-Addressing.

use quick_xml::escape::escape;
use s1post_store::VariableDoc;

use crate::xml::{self, Element};

const WSSE: &str =
    "http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd";
const WSU: &str =
    "http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-utility-1.0.xsd";
const PROFILE: &str =
    "http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-username-token-profile-1.0";
const BASE64: &str = "http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-soap-message-security-1.0#Base64Binary";

/// The `wsse:Security` element to put into `Header`.
#[derive(Default)]
pub struct Security {
    /// Text placed straight into the envelope, may be a `{{variable}}`, not XML-escaped yet.
    pub user: Option<UsernameToken>,
    /// Includes `wsu:Timestamp`; the number is the seconds it stays valid, 0 writes no expiry.
    pub timestamp: Option<u32>,
}

pub struct UsernameToken {
    pub username: String,
    pub password: String,
    /// `PasswordDigest`: the password never travels, only a hash computed before each send.
    pub digest: bool,
}

impl Security {
    /// The XML content, and the script that must run before each send (empty when not needed).
    pub fn build(&self) -> (String, String) {
        let mut inside = String::new();
        let mut script = vec![];
        if let Some(seconds) = self.timestamp {
            script.push("pm.variables.set('wsse_created', new Date().toISOString());".to_owned());
            let mut expires = String::new();
            if seconds > 0 {
                script.push(format!(
                    "pm.variables.set('wsse_expires', new Date(Date.now() + {seconds} * 1000).toISOString());"
                ));
                expires = "<wsu:Expires>{{wsse_expires}}</wsu:Expires>".into();
            }
            inside += &format!(
                "<wsu:Timestamp><wsu:Created>{{{{wsse_created}}}}</wsu:Created>{expires}</wsu:Timestamp>"
            );
        }
        if let Some(token) = &self.user {
            let username = escape(token.username.as_str());
            if token.digest {
                if script.is_empty() {
                    script
                        .push("pm.variables.set('wsse_created', new Date().toISOString());".into());
                }
                script.push(digest(&token.password));
                inside += &format!(
                    "<wsse:UsernameToken><wsse:Username>{username}</wsse:Username>\
                     <wsse:Password Type=\"{PROFILE}#PasswordDigest\">{{{{wsse_digest}}}}</wsse:Password>\
                     <wsse:Nonce EncodingType=\"{BASE64}\">{{{{wsse_nonce}}}}</wsse:Nonce>\
                     <wsu:Created>{{{{wsse_created}}}}</wsu:Created></wsse:UsernameToken>"
                );
            } else {
                let password = escape(token.password.as_str());
                inside += &format!(
                    "<wsse:UsernameToken><wsse:Username>{username}</wsse:Username>\
                     <wsse:Password Type=\"{PROFILE}#PasswordText\">{password}</wsse:Password></wsse:UsernameToken>"
                );
            }
        }
        if inside.is_empty() {
            return (inside, String::new());
        }
        let utility = match inside.contains("wsu:") {
            true => format!(" xmlns:wsu=\"{WSU}\""),
            false => String::new(),
        };
        let header =
            format!("<wsse:Security xmlns:wsse=\"{WSSE}\"{utility}>{inside}</wsse:Security>");
        (spread(&header), script.join("\n"))
    }
}

/// One element per line, indented like the sample envelope, so the user can find what to edit.
fn spread(element: &str) -> String {
    let mut out = String::new();
    let mut depth = 2;
    for (index, part) in element.split("><").enumerate() {
        let closes = part.starts_with('/');
        depth -= usize::from(closes);
        if index > 0 {
            out += &format!(">\n{}<", "  ".repeat(depth));
        }
        out += part;
        depth += usize::from(!closes && !part.contains("</"));
    }
    out
}

/// Variables in `header` that the script sets before each send. Declared here so the body editor does not flag them
/// as missing.
pub fn script_variables(header: &str) -> Vec<VariableDoc> {
    let names = ["wsse_created", "wsse_expires", "wsse_digest", "wsse_nonce"];
    let used = names
        .into_iter()
        .filter(|name| header.contains(&format!("{{{{{name}}}}}")));
    used.map(|name| VariableDoc::new(name, "(set by the pre-request script)"))
        .collect()
}

/// Base64(SHA-1(nonce + created + password)), per the OASIS UsernameToken profile.
fn digest(password: &str) -> String {
    let password = serde_json::Value::String(password.to_owned());
    format!(
        "{{
  const CryptoJS = require('crypto-js');
  const nonce = CryptoJS.lib.WordArray.random(16);
  const secret = pm.variables.get('wsse_created') + pm.variables.replaceIn({password});
  const hash = CryptoJS.SHA1(nonce.clone().concat(CryptoJS.enc.Utf8.parse(secret)));
  pm.variables.set('wsse_nonce', CryptoJS.enc.Base64.stringify(nonce));
  pm.variables.set('wsse_digest', CryptoJS.enc.Base64.stringify(hash));
}}"
    )
}

/// WS-Addressing elements. An empty field writes no element.
#[derive(Default)]
pub struct Addressing {
    /// The 2004/08 version instead of W3C 1.0.
    pub is_old: bool,
    pub action: String,
    pub to: String,
    pub message_id: String,
    pub reply_to: String,
    pub fault_to: String,
}

impl Addressing {
    pub fn build(&self) -> String {
        let namespace = match self.is_old {
            true => "http://schemas.xmlsoap.org/ws/2004/08/addressing",
            false => "http://www.w3.org/2005/08/addressing",
        };
        let tag = |name: &str, value: &str| match value {
            "" => String::new(),
            value => format!(
                "<wsa:{name} xmlns:wsa=\"{namespace}\">{}</wsa:{name}>",
                escape(value)
            ),
        };
        let endpoint = |name: &str, value: &str| match value {
            "" => String::new(),
            value => format!(
                "<wsa:{name} xmlns:wsa=\"{namespace}\"><wsa:Address>{}</wsa:Address></wsa:{name}>",
                escape(value)
            ),
        };
        [
            tag("Action", &self.action),
            tag("To", &self.to),
            tag("MessageID", &self.message_id),
            endpoint("ReplyTo", &self.reply_to),
            endpoint("FaultTo", &self.fault_to),
        ]
        .concat()
    }
}

/// Insert `content` at the start of the envelope's `Header`, adding `Header` if missing. `None` when the text is not
/// a readable SOAP envelope.
pub fn insert_header(envelope: &str, content: &str) -> Option<String> {
    let document = xml::parse(envelope.as_bytes()).ok()?;
    match document.root.child("Header") {
        Some(header) => Some(set_content(
            envelope,
            header,
            &format!("{content}\n"),
            false,
        )),
        None => {
            let body = document.root.child("Body")?;
            let prefix = body.tag.strip_suffix("Body")?;
            let mut out = envelope.to_owned();
            out.insert_str(
                body.at,
                &format!("<{prefix}Header>{content}</{prefix}Header>\n"),
            );
            Some(out)
        }
    }
}

/// Set the content of an element in XML text. `replace` replaces everything, otherwise insert at the start.
pub(crate) fn set_content(text: &str, element: &Element, content: &str, replace: bool) -> String {
    let mut out = text.to_owned();
    match element.inside {
        Some((start, end)) => {
            let end = if replace { end } else { start };
            out.replace_range(start..end, content);
        }
        // Open up a self-closing tag.
        None => {
            let tag = &element.tag;
            let closing = element.tag_end - "/>".len()..element.tag_end;
            out.replace_range(closing, &format!(">{content}</{tag}>"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_security_header_is_laid_out_line_by_line() {
        let security = Security {
            user: None,
            timestamp: Some(60),
        };
        let (header, _) = security.build();
        let lines: Vec<&str> = header.lines().skip(1).collect();
        assert_eq!(
            lines,
            [
                "      <wsu:Timestamp>",
                "        <wsu:Created>{{wsse_created}}</wsu:Created>",
                "        <wsu:Expires>{{wsse_expires}}</wsu:Expires>",
                "      </wsu:Timestamp>",
                "    </wsse:Security>",
            ]
        );
    }
}
