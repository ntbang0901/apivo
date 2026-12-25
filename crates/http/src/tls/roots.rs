use std::sync::OnceLock;

use openssl::{
    error::ErrorStack,
    x509::{
        X509,
        store::{X509Store, X509StoreBuilder},
        verify::X509VerifyFlags,
    },
};

/// Có sẵn trên mọi máy macOS, dùng khi không đọc được Keychain.
const FALLBACK: &str = "/etc/ssl/cert.pem";

/// CA mà macOS tin, đọc một lần cho cả tiến trình. CA thêm vào Keychain sau đó cần mở lại app.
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
    // Người dùng thêm CA trung gian, hay chính chứng chỉ của server, thì cũng tin.
    store.set_flags(X509VerifyFlags::PARTIAL_CHAIN)?;
    for cert in system().iter().chain(extra) {
        store.add_cert(cert.clone())?;
    }
    Ok(store.build())
}
