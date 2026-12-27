//! `server.yaml` trong thư mục dữ liệu. Khóa lạ thì dừng: gõ sai `trustedProxies` mà bị bỏ qua là mở
//! toang cửa.

use std::{
    fs,
    net::{IpAddr, SocketAddr},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Deserializer, de::Error as _};

use crate::{data::clean::Keep, door::error::Trouble};

pub const FILE: &str = "server.yaml";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TlsMode {
    /// Chứng chỉ tự ký, app nhận ra bằng vân tay.
    #[default]
    #[serde(rename = "self")]
    SelfSigned,
    /// Chứng chỉ của người dùng, đọc lại khi file đổi.
    Files,
    /// HTTP trần sau một proxy lo TLS.
    Proxy,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Config {
    pub listen: SocketAddr,
    /// Địa chỉ người khác dùng. Trống thì suy từ `listen`.
    pub address: Option<String>,
    pub tls: TlsMode,
    pub certificate: Option<PathBuf>,
    pub key: Option<PathBuf>,
    pub trusted_proxies: Vec<IpAddr>,
    pub keep: KeepDays,
    pub session: Session,
    pub limits: Sizes,
}

/// Số ngày giữ lịch sử và nhật ký.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct KeepDays {
    pub history: i64,
    pub audit: i64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Session {
    /// Phiên "giữ đăng nhập" hết hạn sau chừng này ngày không dùng.
    pub idle_days: i64,
    /// Và không bao giờ sống quá chừng này ngày.
    pub max_days: i64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sizes {
    /// Byte của thân một lượt gọi JSON.
    #[serde(deserialize_with = "bytes")]
    pub push: usize,
    /// Byte của một file đính kèm.
    #[serde(deserialize_with = "bytes")]
    pub blob: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            listen: SocketAddr::from(([127, 0, 0, 1], 8443)),
            address: None,
            tls: TlsMode::default(),
            certificate: None,
            key: None,
            trusted_proxies: vec![],
            keep: KeepDays::default(),
            session: Session::default(),
            limits: Sizes::default(),
        }
    }
}

impl Default for KeepDays {
    fn default() -> Self {
        Self {
            history: 90,
            audit: 180,
        }
    }
}

impl Default for Session {
    fn default() -> Self {
        Self {
            idle_days: 30,
            max_days: 180,
        }
    }
}

impl Default for Sizes {
    fn default() -> Self {
        Self {
            push: 8 << 20,
            blob: 100 << 20,
        }
    }
}

impl From<KeepDays> for Keep {
    fn from(days: KeepDays) -> Self {
        Keep {
            history: days.history,
            audit: days.audit,
        }
    }
}

/// `8MB`, `512KB` hay một số byte.
fn bytes<'de, D: Deserializer<'de>>(from: D) -> Result<usize, D::Error> {
    let text = String::deserialize(from)?;
    let text = text.trim();
    let split = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(split);
    let unit: usize = match unit.trim().to_ascii_uppercase().as_str() {
        "" | "B" => 1,
        "KB" => 1 << 10,
        "MB" => 1 << 20,
        "GB" => 1 << 30,
        _ => return Err(D::Error::custom("cỡ viết dạng 512KB, 8MB hay 1GB")),
    };
    number
        .parse::<usize>()
        .ok()
        .and_then(|number| number.checked_mul(unit))
        .filter(|&size| size > 0)
        .ok_or_else(|| D::Error::custom("cỡ viết dạng 512KB, 8MB hay 1GB"))
}

impl Config {
    pub fn load(dir: &Path) -> Result<Self, Trouble> {
        let text = fs::read_to_string(dir.join(FILE))
            .map_err(|error| Trouble::invalid(format!("không đọc được {FILE}: {error}")))?;
        Self::parse(&text)
    }

    pub fn parse(text: &str) -> Result<Self, Trouble> {
        // File toàn chú thích thì dùng mặc định.
        let blank = text
            .lines()
            .all(|line| line.trim().is_empty() || line.trim_start().starts_with('#'));
        let config: Self = if blank {
            Self::default()
        } else {
            serde_saphyr::from_str(text)
                .map_err(|error| Trouble::invalid(format!("{FILE} sai: {error}")))?
        };
        config.check()?;
        Ok(config)
    }

    pub fn check(&self) -> Result<(), Trouble> {
        let wrong = |message: &str| Err(Trouble::invalid(format!("{FILE}: {message}")));
        if self.keep.history < 1 || self.keep.audit < 1 {
            return wrong("keep.history và keep.audit ít nhất là 1 ngày");
        }
        if self.session.idle_days < 1 || self.session.max_days < self.session.idle_days {
            return wrong("session.idleDays ít nhất là 1 và không lớn hơn session.maxDays");
        }
        if self.tls == TlsMode::Files && (self.certificate.is_none() || self.key.is_none()) {
            return wrong("tls: files cần cả certificate và key");
        }
        if self.tls != TlsMode::Files && (self.certificate.is_some() || self.key.is_some()) {
            return wrong("certificate và key chỉ dùng với tls: files");
        }
        if self.tls == TlsMode::Proxy {
            if !self.listen.ip().is_loopback() && self.trusted_proxies.is_empty() {
                return wrong(
                    "tls: proxy là HTTP trần, nên listen phải là loopback hoặc phải khai trustedProxies",
                );
            }
        } else if !self.trusted_proxies.is_empty() {
            return wrong("trustedProxies chỉ dùng với tls: proxy");
        }
        if let Some(address) = &self.address
            && !address.starts_with("https://")
        {
            return wrong("address phải bắt đầu bằng https://");
        }
        Ok(())
    }

    /// Địa chỉ in vào link mời và link đặt lại mật khẩu, không có gạch cuối.
    pub fn address(&self) -> String {
        match &self.address {
            Some(address) => address.trim_end_matches('/').to_owned(),
            None => format!("https://{}", self.listen),
        }
    }
}

/// Phần đầu của một địa chỉ như trình duyệt gửi trong header `Origin`.
pub fn origin(address: &str) -> String {
    let lower = address.to_ascii_lowercase();
    let (scheme, rest) = lower.split_once("://").unwrap_or(("https", &lower));
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let port = if scheme == "https" { ":443" } else { ":80" };
    format!("{scheme}://{}", host.strip_suffix(port).unwrap_or(host))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_misspelled_key_is_named_and_stops_the_server() {
        let error = Config::parse("tls: proxy\ntrustedProxy: [127.0.0.1]\n").unwrap_err();
        assert!(error.to_string().contains("trustedProxy"), "{error}");
        let error = Config::parse("keep: { histroy: 3 }\n").unwrap_err();
        assert!(error.to_string().contains("histroy"), "{error}");
    }

    #[test]
    fn plain_http_is_only_for_loopback_or_a_declared_proxy() {
        let outside = "listen: 192.168.1.10:8443\ntls: proxy\n";
        assert!(Config::parse(outside).is_err());
        Config::parse(&format!("{outside}trustedProxies: [192.168.1.2]\n")).unwrap();
        Config::parse("tls: proxy\n").unwrap();
        assert!(Config::parse("tls: none\n").is_err());
        assert!(Config::parse("tls: files\n").is_err());
        assert!(Config::parse("trustedProxies: [127.0.0.1]\n").is_err());
    }

    #[test]
    fn sizes_are_written_with_units_and_defaults_fill_the_rest() {
        let config = Config::parse("limits: { push: 512KB }\n").unwrap();
        assert_eq!(config.limits.push, 512 << 10);
        assert_eq!(config.limits.blob, 100 << 20);
        assert_eq!(config.address(), "https://127.0.0.1:8443");
        assert_eq!(Config::parse("# trống\n").unwrap().keep.audit, 180);
        assert!(Config::parse("limits: { push: nhieu }\n").is_err());
    }

    #[test]
    fn an_origin_drops_the_path_and_the_default_port() {
        assert_eq!(origin("https://May.test:443/s1post/"), "https://may.test");
        assert_eq!(origin("https://10.0.0.1:8443"), "https://10.0.0.1:8443");
    }
}
