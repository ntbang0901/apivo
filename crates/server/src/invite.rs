//! Link mời, dựng lại từ cấu hình mỗi lần cần: chủ server hay đổi `listen` và `address` sau khi chuẩn bị,
//! link in ra lúc đó thành cũ.

use std::path::Path;

use crate::{
    config::{Config, TlsMode},
    door::error::Trouble,
    tls,
};

pub struct Invite {
    pub link: String,
    /// Trống khi TLS do proxy lo.
    pub fingerprint: Option<String>,
}

impl Invite {
    pub fn of(data: &Path, config: &Config) -> Result<Self, Trouble> {
        let certificate = match config.tls {
            TlsMode::Proxy => None,
            TlsMode::Files => config.certificate.clone(),
            TlsMode::SelfSigned => Some(tls::own_files(data).0),
        };
        let fingerprint = certificate.as_deref().map(tls::fingerprint).transpose()?;
        let address = config.address();
        let link = match (config.tls, &fingerprint) {
            // Chứng chỉ có chuỗi tin được thì app kiểm như mọi trang HTTPS.
            (TlsMode::SelfSigned, Some(pin)) => format!("s1post://server?at={address}&cert={pin}"),
            _ => format!("s1post://server?at={address}"),
        };
        Ok(Self { link, fingerprint })
    }
}
