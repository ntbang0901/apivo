use std::sync::OnceLock;

use openssl::{
    error::ErrorStack,
    x509::{
        X509,
        store::{X509Store, X509StoreBuilder},
        verify::X509VerifyFlags,
    },
};

/// Present on every macOS machine, used when the Keychain cannot be read.
const FALLBACK: &str = "/etc/ssl/cert.pem";

/// The CAs macOS trusts, read once per process. CAs added to the Keychain later need an app restart.
fn system() -> &'static [X509] {
    static ROOTS: OnceLock<Vec<X509>> = OnceLock::new();
    ROOTS.get_or_init(|| {
        let found = rustls_native_certs::load_native_certs().certs;
        let roots: Vec<_> = found
            .iter()
            .filter_map(|c| X509::from_der(c).ok())
            .collect();
        if !roots.is_empty() {
            return roots;
        }
        let pem = std::fs::read(FALLBACK).unwrap_or_default();
        X509::stack_from_pem(&pem).unwrap_or_default()
    })
}

pub(super) fn store(extra: &[X509]) -> Result<X509Store, ErrorStack> {
    let mut store = X509StoreBuilder::new()?;
    // Intermediate CAs or even the server certificate added by the user are trusted too.
    store.set_flags(X509VerifyFlags::PARTIAL_CHAIN)?;
    for cert in system().iter().chain(extra) {
        store.add_cert(cert.clone())?;
    }
    Ok(store.build())
}
