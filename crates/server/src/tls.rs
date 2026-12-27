//! Chứng chỉ của server. Với chứng chỉ tự ký, app nhận ra server bằng SHA-256 của nó, không bằng tên
//! hay hạn.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, PoisonError, RwLock},
    time::SystemTime,
};

use openssl::{
    asn1::Asn1Time,
    bn::{BigNum, MsbOption},
    ec::{EcGroup, EcKey},
    hash::MessageDigest,
    nid::Nid,
    pkey::PKey,
    ssl::{SslAcceptor, SslMethod, SslMode},
    x509::{X509, X509NameBuilder},
};

use crate::{
    config::{Config, TlsMode},
    data::open,
    door::error::Trouble,
    random,
};

const YEARS: u32 = 10;

/// Chỗ của cặp tự ký trong thư mục dữ liệu.
pub fn own_files(data: &Path) -> (PathBuf, PathBuf) {
    let dir = data.join("tls");
    (dir.join("cert.pem"), dir.join("key.pem"))
}

/// Sinh khóa P-256 và chứng chỉ tự ký, nếu chưa có.
pub fn ensure_own(data: &Path) -> Result<(), Trouble> {
    let (cert, key) = own_files(data);
    if cert.exists() && key.exists() {
        return Ok(());
    }
    open::private_dir(&data.join("tls"))?;
    let (cert_pem, key_pem) = generate()?;
    open::private_file(&key, &key_pem)?;
    open::private_file(&cert, &cert_pem)?;
    Ok(())
}

fn generate() -> Result<(Vec<u8>, Vec<u8>), Trouble> {
    let group = EcGroup::from_curve_name(Nid::X9_62_PRIME256V1)?;
    let key = PKey::from_ec_key(EcKey::generate(&group)?)?;
    let mut name = X509NameBuilder::new()?;
    name.append_entry_by_text("CN", "s1post-server")?;
    let name = name.build();
    let mut serial = BigNum::new()?;
    serial.rand(64, MsbOption::MAYBE_ZERO, false)?;
    let mut cert = X509::builder()?;
    cert.set_version(2)?;
    cert.set_serial_number(&*serial.to_asn1_integer()?)?;
    cert.set_subject_name(&name)?;
    cert.set_issuer_name(&name)?;
    cert.set_not_before(&*Asn1Time::days_from_now(0)?)?;
    cert.set_not_after(&*Asn1Time::days_from_now(365 * YEARS)?)?;
    cert.set_pubkey(&key)?;
    cert.sign(&key, MessageDigest::sha256())?;
    Ok((cert.build().to_pem()?, key.private_key_to_pem_pkcs8()?))
}

/// `sha256:<hex>` của chứng chỉ đầu tiên trong file.
pub fn fingerprint(certificate: &Path) -> Result<String, Trouble> {
    let cert = X509::from_pem(&read(certificate)?)?;
    let digest = cert.digest(MessageDigest::sha256())?;
    Ok(format!("sha256:{}", random::hex(&digest)))
}

/// Lỗi của máy không nói file nào.
fn read(path: &Path) -> Result<Vec<u8>, Trouble> {
    fs::read(path)
        .map_err(|error| Trouble::invalid(format!("không đọc được {}: {error}", path.display())))
}

/// Cặp chứng chỉ và khóa này có dùng được không.
pub fn check(certificate: &Path, key: &Path) -> Result<(), Trouble> {
    acceptor(certificate, key)
        .map(drop)
        .map_err(|error| Trouble::invalid(format!("không dùng được chứng chỉ: {error}")))
}

fn acceptor(certificate: &Path, key: &Path) -> Result<SslAcceptor, Trouble> {
    let mut chain = X509::stack_from_pem(&read(certificate)?)?.into_iter();
    let first = chain
        .next()
        .ok_or_else(|| Trouble::invalid("file chứng chỉ không có chứng chỉ nào"))?;
    let mut builder = SslAcceptor::mozilla_intermediate_v5(SslMethod::tls_server())?;
    builder.set_certificate(&first)?;
    for next in chain {
        builder.add_extra_chain_cert(next)?;
    }
    builder.set_private_key(&*PKey::private_key_from_pem(&read(key)?)?)?;
    builder.check_private_key()?;
    // Hàng trăm kết nối đang chờ tin thì trả lại bộ đệm của chúng.
    builder.set_mode(SslMode::RELEASE_BUFFERS);
    Ok(builder.build())
}

type Stamp = (Option<SystemTime>, Option<SystemTime>);

/// Bộ nhận TLS đang dùng, thay được khi file của người dùng đổi.
pub struct Tls {
    certificate: PathBuf,
    key: PathBuf,
    current: RwLock<(Arc<SslAcceptor>, Stamp)>,
}

impl Tls {
    /// Trống khi `tls: proxy`.
    pub fn open(data: &Path, config: &Config) -> Result<Option<Self>, Trouble> {
        let (certificate, key) = match (config.tls, &config.certificate, &config.key) {
            (TlsMode::Proxy, ..) => return Ok(None),
            (TlsMode::Files, Some(certificate), Some(key)) => (certificate.clone(), key.clone()),
            _ => {
                ensure_own(data)?;
                own_files(data)
            }
        };
        let stamp = stamp(&certificate, &key);
        let acceptor = acceptor(&certificate, &key)
            .map_err(|error| Trouble::invalid(format!("không dùng được chứng chỉ: {error}")))?;
        Ok(Some(Self {
            current: RwLock::new((Arc::new(acceptor), stamp)),
            certificate,
            key,
        }))
    }

    pub fn acceptor(&self) -> Arc<SslAcceptor> {
        let current = self.current.read().unwrap_or_else(PoisonError::into_inner);
        current.0.clone()
    }

    /// Đọc lại nếu file đã đổi. Bản mới hỏng thì giữ bản đang dùng.
    pub fn reload(&self) -> Result<bool, Trouble> {
        let now = stamp(&self.certificate, &self.key);
        let same = {
            let current = self.current.read().unwrap_or_else(PoisonError::into_inner);
            current.1 == now
        };
        if same {
            return Ok(false);
        }
        let fresh = acceptor(&self.certificate, &self.key)?;
        let mut current = self.current.write().unwrap_or_else(PoisonError::into_inner);
        *current = (Arc::new(fresh), now);
        Ok(true)
    }
}

fn stamp(certificate: &Path, key: &Path) -> Stamp {
    let of = |path: &Path| fs::metadata(path).and_then(|meta| meta.modified()).ok();
    (of(certificate), of(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_new_certificate_keeps_the_old_one() {
        let dir = tempfile::tempdir().unwrap();
        let tls = Tls::open(dir.path(), &Config::default()).unwrap().unwrap();
        let (certificate, key) = own_files(dir.path());
        let old = tls.acceptor();
        assert!(!tls.reload().unwrap());
        fs::write(&certificate, "không phải chứng chỉ").unwrap();
        assert!(tls.reload().is_err());
        assert!(Arc::ptr_eq(&old, &tls.acceptor()));
        fs::remove_file(&certificate).unwrap();
        fs::remove_file(&key).unwrap();
        ensure_own(dir.path()).unwrap();
        assert!(tls.reload().unwrap());
        assert!(!Arc::ptr_eq(&old, &tls.acceptor()));
    }
}
