//! Reads client certificates from PEM and PFX.

use std::{io, path::Path, sync::OnceLock};

use openssl::{
    error::ErrorStack,
    pkcs12::{ParsedPkcs12_2, Pkcs12},
    pkey::{PKey, Private},
    provider::Provider,
    ssl::SslContextBuilder,
    x509::X509,
};

use crate::{CertSource, ClientCert, HttpError};

pub(super) struct Identity {
    cert: X509,
    key: PKey<Private>,
    chain: Vec<X509>,
}

impl Identity {
    pub fn apply(&self, context: &mut SslContextBuilder) -> Result<(), ErrorStack> {
        context.set_certificate(&self.cert)?;
        context.set_private_key(&self.key)?;
        for cert in &self.chain {
            context.add_extra_chain_cert(cert.clone())?;
        }
        Ok(())
    }
}

pub(super) fn load(source: &ClientCert) -> Result<Identity, HttpError> {
    let passphrase = source.passphrase.as_deref();
    match &source.source {
        CertSource::Pem { cert, key } => load_pem(cert, key.as_deref().unwrap_or(cert), passphrase),
        CertSource::Pfx(path) => load_pfx(path, passphrase),
    }
}

pub(super) fn read_certificates(path: &Path) -> Result<Vec<X509>, HttpError> {
    let certs = X509::stack_from_pem(&read(path)?)
        .map_err(|_| broken(path, "the file has a corrupted PEM certificate"))?;
    if certs.is_empty() {
        return Err(broken(path, "the file has no PEM certificate"));
    }
    Ok(certs)
}

fn load_pem(cert: &Path, key: &Path, passphrase: Option<&str>) -> Result<Identity, HttpError> {
    let certs = read_certificates(cert)?;
    let pem = read(key)?;
    let mut asked = false;
    // Not the variant without a callback: it asks for the passphrase on the terminal and hangs the app.
    let parsed = PKey::private_key_from_pem_callback(&pem, |buffer| {
        asked = true;
        let secret = passphrase.unwrap_or_default().as_bytes();
        let len = secret.len().min(buffer.len());
        buffer[..len].copy_from_slice(&secret[..len]);
        Ok(len)
    });
    let key_pair = parsed.map_err(|_| {
        let reason = match (asked, passphrase) {
            (true, None) => "the private key is encrypted and no passphrase was entered",
            (true, Some(_)) => "wrong passphrase for the private key",
            (false, _) => "the file has no readable PEM private key",
        };
        broken(key, reason)
    })?;
    pair(certs, key_pair)
        .ok_or_else(|| broken(key, "the private key does not match any certificate"))
}

fn load_pfx(path: &Path, passphrase: Option<&str>) -> Result<Identity, HttpError> {
    let file =
        Pkcs12::from_der(&read(path)?).map_err(|_| broken(path, "this is not a PFX file"))?;
    let secret = passphrase.unwrap_or_default();
    if secret.contains('\0') {
        return Err(broken(path, "wrong passphrase for the PFX file"));
    }
    let parsed = open_pfx(&file, secret).map_err(|_| match passphrase {
        Some(_) => broken(
            path,
            "wrong passphrase for the PFX file, or the file is corrupted",
        ),
        None => broken(
            path,
            "the PFX file is encrypted and no passphrase was entered",
        ),
    })?;
    let key = parsed
        .pkey
        .ok_or_else(|| broken(path, "the PFX file has no private key"))?;
    let mut certs: Vec<_> = parsed.cert.into_iter().collect();
    certs.extend(parsed.ca.into_iter().flatten());
    pair(certs, key).ok_or_else(|| broken(path, "the private key does not match any certificate"))
}

fn open_pfx(file: &Pkcs12, secret: &str) -> Result<ParsedPkcs12_2, ErrorStack> {
    file.parse2(secret).or_else(|error| {
        // PFX files exported by old Windows use RC2, which only the "legacy" provider opens. Loaded only
        // when needed and kept forever, because unloading it would break keys in use.
        static LEGACY: OnceLock<Option<Provider>> = OnceLock::new();
        let legacy = LEGACY.get_or_init(|| Provider::try_load(None, "legacy", true).ok());
        if legacy.is_some() {
            file.parse2(secret)
        } else {
            Err(error)
        }
    })
}

/// Files usually put the client certificate first, but not always.
fn pair(mut certs: Vec<X509>, key: PKey<Private>) -> Option<Identity> {
    let at = certs
        .iter()
        .position(|cert| cert.public_key().is_ok_and(|public| public.public_eq(&key)))?;
    Some(Identity {
        cert: certs.remove(at),
        key,
        chain: certs,
    })
}

fn read(path: &Path) -> Result<Vec<u8>, HttpError> {
    std::fs::read(path).map_err(|source| HttpError::File {
        path: path.to_owned(),
        source,
    })
}

fn broken(path: &Path, reason: &str) -> HttpError {
    HttpError::File {
        path: path.to_owned(),
        source: io::Error::new(io::ErrorKind::InvalidData, reason),
    }
}
