//! The invite link, rebuilt from the configuration whenever needed: the owner often changes
//! `listen` and `address` after setup, which would leave a link printed back then out of date.

use std::path::Path;

use crate::{
    config::{Config, TlsMode},
    door::error::Trouble,
    tls,
};

#[derive(Debug)]
pub struct Invite {
    pub link: String,
    /// Empty when the proxy handles TLS.
    pub fingerprint: Option<String>,
}

impl Invite {
    pub fn of(data: &Path, config: &Config) -> Result<Self, Trouble> {
        let certificate = match config.tls {
            TlsMode::Proxy => None,
            // Not there yet right after a restore on another machine.
            TlsMode::Files => config.certificate.clone().filter(|file| file.exists()),
            TlsMode::SelfSigned => Some(tls::own_files(data).0),
        };
        let fingerprint = certificate.as_deref().map(tls::fingerprint).transpose()?;
        let address = config.address();
        let link = match (config.tls, &fingerprint) {
            // A certificate with a trusted chain is checked by the app like any HTTPS site.
            (TlsMode::SelfSigned, Some(pin)) => format!("apivo://server?at={address}&cert={pin}"),
            _ => format!("apivo://server?at={address}"),
        };
        Ok(Self { link, fingerprint })
    }
}
