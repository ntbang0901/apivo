//! Why no response arrived, and what the user should do next.

use s1post_http::{HttpError, SendError};
use s1post_runner::{Delivery, LOGIN_NEEDED, NO_KEYS, NO_TOKEN, Redactor, Source};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::domain::{keystore, vault};

/// Error kind, for the UI to offer the right button.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum FailureKind {
    Dns,
    Connect,
    /// The server certificate is not trusted.
    Certificate,
    /// This port speaks plain HTTP.
    NotTls,
    Tls,
    /// A client certificate is missing or rejected.
    ClientCertificate,
    Proxy,
    Timeout,
    Redirects,
    Protocol,
    Closed,
    BodyTooLarge,
    HeadersTooLarge,
    /// The URL is invalid so nothing was sent.
    Url,
    /// A header name or value holds characters that cannot be sent.
    Header,
    /// The request is invalid elsewhere so nothing was sent.
    Invalid,
    /// A file outside the workspace directory.
    OutsideFile,
    File,
    /// The certificate file set in Settings cannot be read.
    CertificateFile,
    /// Someone must sign in before sending.
    LoginNeeded,
    /// Getting or refreshing a token failed.
    Token,
    /// A vault value may not go to this host, see `Failure::barred`.
    VaultHost,
    /// The vault is locked and the user did not unlock it.
    VaultLocked,
    /// The value could not be fetched from the external store.
    Keystore,
    /// The external store needs sign-in.
    KeystoreSignIn,
    /// `{{?One-time code}}` questions still unanswered.
    Unanswered,
    #[default]
    Other,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Failure {
    pub kind: FailureKind,
    /// Node-style code, such as `ECONNREFUSED`.
    pub code: String,
    pub message: String,
    /// What the user should try.
    pub hint: Option<String>,
    pub barred: Option<BarredView>,
    /// The external store could not give the value.
    pub keystore: Option<KeystoreFailure>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct KeystoreFailure {
    /// Connection name.
    pub store: String,
    /// Vault item name.
    pub item: String,
}

impl KeystoreFailure {
    /// Read from the message `domain::keystore` writes.
    fn read(reason: &str) -> Option<Self> {
        let start = [keystore::FETCH_FAILED, keystore::SIGN_IN_NEEDED]
            .into_iter()
            .find_map(|prefix| Some(reason.split_once(prefix)?.1))?;
        let (store, rest) = start.split_once('"')?;
        let (_, item) = rest.split_once("item \"")?;
        let end = [item.find("\": "), item.find("\". ")];
        let item = &item[..end.into_iter().flatten().min()?];
        Some(Self {
            store: store.to_owned(),
            item: item.to_owned(),
        })
    }
}

/// A vault item held back because the receiving host is not in its allowed list.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct BarredView {
    /// Vault item name.
    pub name: String,
    /// With the port when not the default.
    pub host: String,
    /// The server redirected there, rather than the request being sent straight to it.
    pub redirected: bool,
}

/// Times a vault value was held back while sending one request, including the token step and script
/// requests. Identical ones are recorded once.
#[derive(Clone, Default)]
pub(crate) struct Barred(Vec<(Source, BarredView)>);

impl Barred {
    pub fn hear(&mut self, source: Source, result: &Delivery) {
        if let Err(error) = result
            && let Some(view) = BarredView::of(error)
            && !self.0.contains(&(source, view.clone()))
        {
            self.0.push((source, view));
        }
    }

    pub fn views(&self) -> Vec<BarredView> {
        let mut views: Vec<BarredView> = vec![];
        for (_, view) in &self.0 {
            if !views.contains(view) {
                views.push(view.clone());
            }
        }
        views
    }

    /// The latest time at the token step.
    pub fn at_login(&self) -> Option<&BarredView> {
        let mut found = self.0.iter().rev();
        let (_, view) = found.find(|(source, _)| *source == Source::Token)?;
        Some(view)
    }
}

impl BarredView {
    fn of(error: &SendError) -> Option<Self> {
        let HttpError::Barred(barred) = &error.error else {
            return None;
        };
        Some(Self {
            name: barred.secret.clone(),
            host: barred.host.clone(),
            redirected: barred.redirected,
        })
    }
}

impl Failure {
    pub fn of(error: &SendError, redactor: &Redactor) -> Self {
        let kind = kind(&error.error);
        Self {
            kind,
            code: error.error.code().into(),
            message: redactor.text(&error.error.to_string()).into_owned(),
            hint: hint(kind, &error.error).map(str::to_owned),
            barred: BarredView::of(error),
            keystore: None,
        }
    }

    pub fn not_sent(reason: &str) -> Self {
        let kind = kind_of_reason(reason);
        Self {
            kind,
            code: "NOT_SENT".into(),
            message: reason.into(),
            hint: match kind {
                FailureKind::OutsideFile => Some(
                    "Move the file into the workspace folder, or allow sending files from outside \
                     it."
                    .into(),
                ),
                FailureKind::Token if reason.starts_with(NO_TOKEN) => {
                    Some("The request and response of the token step are in the console.".into())
                }
                _ => None,
            },
            barred: None,
            keystore: KeystoreFailure::read(reason),
        }
    }

    /// No token, because the token provider is not in this item's list.
    pub fn bar(&mut self, barred: BarredView) {
        self.kind = FailureKind::VaultHost;
        self.barred = Some(barred);
        self.hint = None;
    }

    /// A broken certificate file in Settings stops every request.
    pub fn certificate_file(reason: String) -> Self {
        Self {
            kind: FailureKind::CertificateFile,
            code: "NOT_SENT".into(),
            message: reason,
            hint: Some("Fix the file path or password on the Certificates page.".into()),
            barred: None,
            keystore: None,
        }
    }
}

fn kind(error: &HttpError) -> FailureKind {
    let code = error.code();
    match error {
        HttpError::Dns { .. } => FailureKind::Dns,
        // The engine puts "proxy" before the address when the proxy itself is unreachable.
        HttpError::Connect { address, .. } if address.starts_with("proxy ") => FailureKind::Proxy,
        HttpError::Connect { .. } => FailureKind::Connect,
        // The EPROTO code covers many TLS errors, so the whole message must be read.
        HttpError::Tls { reason, .. } => match code {
            _ if reason.contains("does not speak TLS") => FailureKind::NotTls,
            _ if code != "EPROTO" => FailureKind::Certificate,
            _ if reason.contains("client certificate") => FailureKind::ClientCertificate,
            _ => FailureKind::Tls,
        },
        // Only the sync path pins certificates; user requests do not.
        HttpError::WrongServer { .. } => FailureKind::Certificate,
        HttpError::Proxy { .. } => FailureKind::Proxy,
        HttpError::Timeout { .. } => FailureKind::Timeout,
        HttpError::TooManyRedirects { .. } => FailureKind::Redirects,
        HttpError::Protocol(_) => FailureKind::Protocol,
        HttpError::Closed => FailureKind::Closed,
        HttpError::BodyTooLarge { .. } => FailureKind::BodyTooLarge,
        HttpError::HeadersTooLarge { .. } => FailureKind::HeadersTooLarge,
        HttpError::InvalidRequest(reason) => match code {
            "ERR_INVALID_URL" | "ERR_INVALID_PROTOCOL" | "ERR_UNESCAPED_CHARACTERS" => {
                FailureKind::Url
            }
            // A wrong method carries this code too, so the whole message must be read.
            "ERR_INVALID_HTTP_TOKEN" | "ERR_INVALID_CHAR" if reason.contains("header") => {
                FailureKind::Header
            }
            _ => FailureKind::Invalid,
        },
        HttpError::Barred(_) => FailureKind::VaultHost,
        HttpError::File { .. } => FailureKind::File,
        // Only reached when stopped before any header.
        HttpError::Stopped | HttpError::Io(_) => FailureKind::Other,
    }
}

/// The engine returns only text when nothing was sent, so the kind is recognised from it.
fn kind_of_reason(reason: &str) -> FailureKind {
    // Ask first, since the reason may carry provider text, and the vault may lock mid sign-in.
    if reason.contains(vault::LOCKED) {
        FailureKind::VaultLocked
    } else if reason.contains(keystore::SIGN_IN_NEEDED) {
        FailureKind::KeystoreSignIn
    } else if reason.contains(keystore::FETCH_FAILED) {
        FailureKind::Keystore
    } else if reason.contains("unanswered: ") {
        FailureKind::Unanswered
    } else if reason.starts_with(LOGIN_NEEDED) {
        FailureKind::LoginNeeded
    } else if reason.starts_with(NO_TOKEN) || reason.starts_with(NO_KEYS) {
        FailureKind::Token
    } else if reason.contains(" is outside the working directory ") {
        FailureKind::OutsideFile
    } else if reason.contains("could not open file ")
        || reason.contains(" is a directory, not a file")
    {
        FailureKind::File
    } else if reason.contains("URL") {
        FailureKind::Url
    } else {
        FailureKind::Invalid
    }
}

fn hint(kind: FailureKind, error: &HttpError) -> Option<&'static str> {
    Some(match kind {
        FailureKind::Dns => {
            "Check that the domain is spelled correctly and that the machine is online or connected to the VPN."
        }
        FailureKind::Connect if error.code() == "ECONNREFUSED" => {
            "Check that the server is running and the port is right."
        }
        FailureKind::Connect => {
            "Could not reach the server. Check the network, VPN, firewall and proxy."
        }
        FailureKind::Certificate => {
            "If you trust this server, turn off certificate verification for this request, or add the CA that issued it."
        }
        FailureKind::NotTls => {
            "This server does not seem to use TLS. Try http:// instead of https://."
        }
        FailureKind::Tls => "Check the TLS version and cipher suites in the request's Settings.",
        FailureKind::ClientCertificate => {
            "Add a client certificate for this address on the Certificates page."
        }
        FailureKind::Proxy => "Check the proxy in Settings.",
        FailureKind::Timeout => match error {
            HttpError::Timeout {
                connecting: true, ..
            } => "Could not connect to the server. Check the address, port, VPN and firewall.",
            _ => "The server took longer to respond than the current limit.",
        },
        FailureKind::Redirects => {
            "The server redirects in a loop. Turn off automatic redirects to see each step."
        }
        FailureKind::Protocol => "You can accept non-standard responses for this request.",
        FailureKind::Closed => "Try sending again. If it keeps happening, check the server log.",
        FailureKind::BodyTooLarge => "Raise the response size limit in Settings.",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use std::{io, time::Duration};

    use super::*;

    fn failure(error: HttpError) -> Failure {
        let error = SendError {
            error,
            hops: vec![],
        };
        Failure::of(&error, &Redactor::new())
    }

    fn tls(reason: &str) -> HttpError {
        HttpError::Tls {
            host: "a.vn".into(),
            reason: reason.into(),
        }
    }

    #[test]
    fn every_error_has_a_kind_the_screen_can_act_on() {
        use FailureKind as K;
        let connect = |address: &str| HttpError::Connect {
            address: address.into(),
            source: io::ErrorKind::ConnectionRefused.into(),
        };
        let proxy = HttpError::Proxy {
            proxy: "http://p".into(),
            reason: "407".into(),
        };
        let dns = HttpError::Dns {
            host: "a".into(),
            reason: "b".into(),
        };
        let file = HttpError::File {
            path: "a.txt".into(),
            source: io::ErrorKind::NotFound.into(),
        };
        let invalid = |reason: &str| HttpError::InvalidRequest(reason.into());
        for (error, expected) in [
            (dns, K::Dns),
            (connect("a.vn:1"), K::Connect),
            (connect("proxy http://p:1"), K::Proxy),
            (
                tls("self-signed (DEPTH_ZERO_SELF_SIGNED_CERT)"),
                K::Certificate,
            ),
            (
                tls("wrong name (ERR_TLS_CERT_ALTNAME_INVALID)"),
                K::Certificate,
            ),
            (tls("this port does not speak TLS (EPROTO)"), K::NotTls),
            (
                tls("the server requires a client certificate [x]"),
                K::ClientCertificate,
            ),
            (tls("the server closed the connection"), K::Tls),
            (proxy, K::Proxy),
            (
                HttpError::Timeout {
                    limit: Duration::ZERO,
                    connecting: false,
                },
                K::Timeout,
            ),
            (HttpError::TooManyRedirects { max: 1 }, K::Redirects),
            (HttpError::Protocol("x".into()), K::Protocol),
            (HttpError::Closed, K::Closed),
            (HttpError::BodyTooLarge { limit: 1 }, K::BodyTooLarge),
            (HttpError::HeadersTooLarge { limit: 1 }, K::HeadersTooLarge),
            (invalid("the URL has no host (ERR_INVALID_URL)"), K::Url),
            (
                invalid("invalid header name (ERR_INVALID_HTTP_TOKEN)"),
                K::Header,
            ),
            (invalid("method sai (ERR_INVALID_HTTP_TOKEN)"), K::Invalid),
            (file, K::File),
            (HttpError::Io(io::ErrorKind::Other.into()), K::Other),
        ] {
            let shown = error.to_string();
            assert_eq!(failure(error).kind, expected, "{shown}");
        }
    }

    #[test]
    fn the_store_and_item_are_read_back_from_the_reason() {
        for reason in [
            "not signed in to store \"Vault\", needed for item \"khóa \"a\"\". Sign in and send again",
            "could not get the value from store \"Vault\" for item \"khóa \"a\"\": no such secret",
        ] {
            let found = Failure::not_sent(reason).keystore.unwrap();
            assert_eq!(
                (&*found.store, &*found.item),
                ("Vault", "khóa \"a\""),
                "{reason}"
            );
        }
        assert_eq!(Failure::not_sent("the URL is empty").keystore, None);
    }

    #[test]
    fn an_address_that_never_answers_is_not_called_a_slow_server() {
        let hint = |connecting| {
            let limit = Duration::ZERO;
            failure(HttpError::Timeout { limit, connecting })
                .hint
                .unwrap()
        };
        assert!(hint(false).contains("longer to respond than"));
        assert!(hint(true).contains("Could not connect"));
    }

    #[test]
    fn the_hint_does_not_say_the_error_a_second_time() {
        let shown = failure(HttpError::Connect {
            address: "127.0.0.1:9".into(),
            source: io::ErrorKind::ConnectionRefused.into(),
        });
        assert!(
            shown.message.contains("listening on that port"),
            "{}",
            shown.message
        );
        let hint = shown.hint.unwrap();
        assert!(!hint.contains("listening on that port"), "{hint}");
    }

    #[test]
    fn a_secret_in_the_error_is_hidden() {
        let mut redactor = Redactor::new();
        redactor.hide("rat-kin.vn");
        let error = SendError {
            error: HttpError::Dns {
                host: "rat-kin.vn".into(),
                reason: "none".into(),
            },
            hops: vec![],
        };
        let shown = Failure::of(&error, &redactor);
        assert!(!shown.message.contains("rat-kin"), "{}", shown.message);
    }
}
