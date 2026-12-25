//! Đọc chứng chỉ client từ PEM và PFX.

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
        .map_err(|_| broken(path, "file có chứng chỉ PEM bị hỏng"))?;
    if certs.is_empty() {
        return Err(broken(path, "file không có chứng chỉ PEM nào"));
    }
    Ok(certs)
}

fn load_pem(cert: &Path, key: &Path, passphrase: Option<&str>) -> Result<Identity, HttpError> {
    let certs = read_certificates(cert)?;
    let pem = read(key)?;
    let mut asked = false;
    // Không dùng bản không có callback: nó sẽ hỏi mật khẩu ngay trên terminal và treo app.
    let parsed = PKey::private_key_from_pem_callback(&pem, |buffer| {
        asked = true;
        let secret = passphrase.unwrap_or_default().as_bytes();
        let len = secret.len().min(buffer.len());
        buffer[..len].copy_from_slice(&secret[..len]);
        Ok(len)
    });
    let key_pair = parsed.map_err(|_| {
        let reason = match (asked, passphrase) {
            (true, None) => "khóa riêng có mật khẩu nhưng chưa nhập mật khẩu",
            (true, Some(_)) => "sai mật khẩu của khóa riêng",
            (false, _) => "file không có khóa riêng PEM đọc được",
        };
        broken(key, reason)
    })?;
    pair(certs, key_pair).ok_or_else(|| broken(key, "khóa riêng không khớp với chứng chỉ nào"))
}

fn load_pfx(path: &Path, passphrase: Option<&str>) -> Result<Identity, HttpError> {
    let file = Pkcs12::from_der(&read(path)?).map_err(|_| broken(path, "file không phải PFX"))?;
    let secret = passphrase.unwrap_or_default();
    if secret.contains('\0') {
        return Err(broken(path, "sai mật khẩu của file PFX"));
    }
    let parsed = open_pfx(&file, secret).map_err(|_| match passphrase {
        Some(_) => broken(path, "sai mật khẩu của file PFX, hoặc file bị hỏng"),
        None => broken(path, "file PFX có mật khẩu nhưng chưa nhập mật khẩu"),
    })?;
    let key = parsed
        .pkey
        .ok_or_else(|| broken(path, "file PFX không có khóa riêng"))?;
    let mut certs: Vec<_> = parsed.cert.into_iter().collect();
    certs.extend(parsed.ca.into_iter().flatten());
    pair(certs, key).ok_or_else(|| broken(path, "khóa riêng không khớp với chứng chỉ nào"))
}

fn open_pfx(file: &Pkcs12, secret: &str) -> Result<ParsedPkcs12_2, ErrorStack> {
    file.parse2(secret).or_else(|error| {
        // PFX xuất từ Windows đời cũ dùng RC2, chỉ mở được bằng provider "legacy". Chỉ nạp khi
        // cần, và giữ mãi vì gỡ ra sẽ làm hỏng khóa đang dùng.
        static LEGACY: OnceLock<Option<Provider>> = OnceLock::new();
        let legacy = LEGACY.get_or_init(|| Provider::try_load(None, "legacy", true).ok());
        if legacy.is_some() {
            file.parse2(secret)
        } else {
            Err(error)
        }
    })
}

/// File thường để chứng chỉ client đứng đầu, nhưng không phải lúc nào cũng vậy.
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
