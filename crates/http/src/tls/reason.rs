//! Turns OpenSSL errors into messages that say what to do.

use std::{cmp::Ordering, io};

use openssl::{
    asn1::Asn1Time,
    error::ErrorStack,
    ssl::Error,
    x509::{X509Ref, X509StoreContextRef},
};

use super::info::alt_names;
use crate::error::{explain, tagged};

/// Why the certificate chain was not accepted.
pub(super) fn from_chain(chain: &X509StoreContextRef, host: &str) -> String {
    let error = chain.error();
    let first = chain.chain().and_then(|list| list.get(0));
    let leaf = first.or_else(|| chain.current_cert());
    let alone = chain.chain().is_none_or(|list| list.len() < 2);
    let (reason, code) = match error.as_raw() {
        // Both expired and untrusted: it has to be renewed whether or not the CA is trusted.
        18..=21 if leaf.is_some_and(is_expired) => (
            format!("{}, and this machine does not trust its issuer either", expired(leaf)),
            "CERT_HAS_EXPIRED",
        ),
        2 => ("the CA that signed the certificate was not found".into(), "UNABLE_TO_GET_ISSUER_CERT"),
        7 => ("the certificate signature is wrong".into(), "CERT_SIGNATURE_FAILURE"),
        9 => ("the certificate is not valid yet, or this machine's clock is wrong".into(), "CERT_NOT_YET_VALID"),
        10 => (expired(leaf), "CERT_HAS_EXPIRED"),
        18 => ("the certificate is self-signed and not in the trust store".into(), "DEPTH_ZERO_SELF_SIGNED_CERT"),
        19 => ("untrusted CA: the certificate chain ends at an unknown CA".into(), "SELF_SIGNED_CERT_IN_CHAIN"),
        20 => (
            "untrusted CA: this machine does not have the CA that signed the certificate, or the server did not send an intermediate certificate".into(),
            // Node tells the two cases apart by whether the server sent any other certificate.
            if alone { "UNABLE_TO_VERIFY_LEAF_SIGNATURE" } else { "UNABLE_TO_GET_ISSUER_CERT_LOCALLY" },
        ),
        21 => ("untrusted CA: the certificate signature could not be verified".into(), "UNABLE_TO_VERIFY_LEAF_SIGNATURE"),
        23 => ("the certificate has been revoked".into(), "CERT_REVOKED"),
        62 | 64 => (wrong_name(leaf, host), "ERR_TLS_CERT_ALTNAME_INVALID"),
        _ => (format!("the certificate is not valid: {}", error.error_string()), "CERT_UNTRUSTED"),
    };
    tagged(&reason, code)
}

fn is_expired(cert: &X509Ref) -> bool {
    let now = Asn1Time::days_from_now(0);
    now.is_ok_and(|now| cert.not_after().compare(&now).is_ok_and(Ordering::is_lt))
}

fn expired(leaf: Option<&X509Ref>) -> String {
    match leaf.filter(|leaf| is_expired(leaf)) {
        Some(leaf) => format!("the certificate expired on {}", leaf.not_after()),
        None => "a CA in the certificate chain has expired".into(),
    }
}

fn wrong_name(leaf: Option<&X509Ref>, host: &str) -> String {
    let names = leaf.map(alt_names).unwrap_or_default();
    if names.is_empty() {
        return format!("host name mismatch: the certificate is not issued for {host}");
    }
    let shown = names[..names.len().min(5)].join(", ");
    let more = if names.len() > 5 { ", …" } else { "" };
    format!("host name mismatch: the certificate is issued for {shown}{more}, not {host}")
}

pub(super) fn from_handshake(error: &Error) -> String {
    if let Some(io) = error.io_error() {
        return match io.kind() {
            io::ErrorKind::ConnectionReset | io::ErrorKind::UnexpectedEof => cut_off(),
            _ => explain(io),
        };
    }
    match error.ssl_error() {
        Some(stack) if !stack.errors().is_empty() => from_stack(stack),
        _ => cut_off(),
    }
}

fn cut_off() -> String {
    let reason = "the server closed the connection during the handshake; it may not accept any enabled TLS version or cipher suite";
    tagged(reason, "ECONNRESET")
}

pub(super) fn from_stack(stack: &ErrorStack) -> String {
    let raw = stack
        .errors()
        .iter()
        .find_map(|e| e.reason())
        .unwrap_or("unknown OpenSSL error");
    let has = |text: &str| raw.contains(text);
    if has("wrong version number") || has("http request") || has("packet length too long") {
        let reason = "this port does not speak TLS; try http://";
        return tagged(reason, "EPROTO");
    }
    let hint = if has("certificate required") {
        "the server requires a client certificate"
    } else if has("alert handshake failure") {
        "the server refused: there is no shared cipher suite, or it requires a client certificate"
    } else if has("alert protocol version") || has("unsupported protocol") {
        "the server accepts none of the enabled TLS versions; for an old server, turn off TLS 1.2 and 1.3 to use an older one"
    } else if has("alert") && (has("certificate") || has("unknown ca") || has("access denied")) {
        "the server rejected the client certificate"
    } else if has("no application protocol") {
        "the server does not support the selected HTTP version"
    } else if has("key too small") || has("too weak") || has("legacy sigalg") {
        "the server uses a key or signature that is too weak; pick a specific cipher suite to connect anyway"
    } else if has("unsafe legacy renegotiation") {
        "the server uses unsafe legacy TLS; pick a specific cipher suite to connect anyway"
    } else {
        return raw.to_owned();
    };
    format!("{hint} [{raw}]")
}

/// TLS errors after the handshake. With TLS 1.3, this is when the server rejects a client certificate.
pub(crate) fn read_failure(error: &io::Error) -> Option<String> {
    let inner = error.get_ref()?.downcast_ref::<Error>()?;
    let stack = inner.ssl_error()?;
    // Writing to a broken pipe also leaves an entry with no message; keep room for the server's real alert.
    let told = stack.errors().iter().any(|error| error.reason().is_some());
    told.then(|| from_stack(stack))
}
