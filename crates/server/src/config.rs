//! `server.yaml` in the data folder. An unknown key stops the server: a mistyped `trustedProxies`
//! that was silently ignored would leave the door wide open.

use std::{
    fs,
    net::{IpAddr, SocketAddr},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Deserializer, de::Error as _};

use crate::{data::clean::Keep, door::error::Trouble};

mod backups;

pub use backups::Backups;

pub const FILE: &str = "server.yaml";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TlsMode {
    /// Self-signed certificate, recognized by the app by its fingerprint.
    #[default]
    #[serde(rename = "self")]
    SelfSigned,
    /// The user's own certificate, reread when the file changes.
    Files,
    /// Plain HTTP behind a proxy that handles TLS.
    Proxy,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Config {
    pub listen: SocketAddr,
    /// The address others use. Empty means it is derived from `listen`.
    pub address: Option<String>,
    pub tls: TlsMode,
    pub certificate: Option<PathBuf>,
    pub key: Option<PathBuf>,
    pub trusted_proxies: Vec<IpAddr>,
    pub keep: KeepDays,
    pub session: Session,
    pub limits: Sizes,
    /// Without it the server sends no mail, and a forgotten password needs its owner.
    pub mail: Option<Mail>,
    pub backup: Backups,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Mail {
    pub host: String,
    #[serde(default = "submission")]
    pub port: u16,
    #[serde(default)]
    pub security: Security,
    pub user: Option<String>,
    /// A file holding the password, so it is not written in this one.
    pub password_file: Option<PathBuf>,
    /// Such as `apivo <no-reply@example.com>`.
    pub from: String,
    /// PEM certificates to trust the mail server by, besides the ones this system lists.
    pub ca: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Security {
    #[default]
    Starttls,
    Tls,
    /// Plain text, only to a mail server on this machine.
    None,
}

fn submission() -> u16 {
    587
}

/// Days to keep history and the audit log.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct KeepDays {
    pub history: i64,
    pub audit: i64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Session {
    /// A "stay signed in" session expires after this many days without use.
    pub idle_days: i64,
    /// And it never lives longer than this many days.
    pub max_days: i64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sizes {
    /// Bytes in the body of a JSON call.
    #[serde(deserialize_with = "bytes")]
    pub push: usize,
    /// Bytes in one attached file.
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
            mail: None,
            backup: Backups::default(),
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

/// `8MB`, `512KB` or a number of bytes.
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
        _ => return Err(D::Error::custom("write sizes like 512KB, 8MB or 1GB")),
    };
    number
        .parse::<usize>()
        .ok()
        .and_then(|number| number.checked_mul(unit))
        .filter(|&size| size > 0)
        .ok_or_else(|| D::Error::custom("write sizes like 512KB, 8MB or 1GB"))
}

impl Config {
    pub fn load(dir: &Path) -> Result<Self, Trouble> {
        let text = fs::read_to_string(dir.join(FILE))
            .map_err(|error| Trouble::invalid(format!("could not read {FILE}: {error}")))?;
        Self::parse(&text)
    }

    pub fn parse(text: &str) -> Result<Self, Trouble> {
        // A file of only comments means the defaults.
        let blank = text
            .lines()
            .all(|line| line.trim().is_empty() || line.trim_start().starts_with('#'));
        let config: Self = if blank {
            Self::default()
        } else {
            serde_saphyr::from_str(text)
                .map_err(|error| Trouble::invalid(format!("invalid {FILE}: {error}")))?
        };
        config.check()?;
        Ok(config)
    }

    pub fn check(&self) -> Result<(), Trouble> {
        let wrong = |message: &str| Err(Trouble::invalid(format!("{FILE}: {message}")));
        if self.keep.history < 1 || self.keep.audit < 1 {
            return wrong("keep.history and keep.audit must be at least 1 day");
        }
        if self.session.idle_days < 1 || self.session.max_days < self.session.idle_days {
            return wrong("session.idleDays must be at least 1 and no larger than session.maxDays");
        }
        if self.tls == TlsMode::Files && (self.certificate.is_none() || self.key.is_none()) {
            return wrong("tls: files needs both certificate and key");
        }
        if self.tls != TlsMode::Files && (self.certificate.is_some() || self.key.is_some()) {
            return wrong("certificate and key are only used with tls: files");
        }
        if self.tls == TlsMode::Proxy {
            if !self.listen.ip().is_loopback() && self.trusted_proxies.is_empty() {
                return wrong(
                    "tls: proxy is plain HTTP, so listen must be a loopback address or \
                        trustedProxies must be set",
                );
            }
        } else if !self.trusted_proxies.is_empty() {
            return wrong("trustedProxies is only used with tls: proxy");
        }
        if let Some(address) = &self.address
            && !address.starts_with("https://")
        {
            return wrong("address must start with https://");
        }
        if let Some(mail) = &self.mail {
            if mail.user.is_some() != mail.password_file.is_some() {
                return wrong("mail.user and mail.passwordFile go together");
            }
            let local = matches!(mail.host.as_str(), "127.0.0.1" | "::1" | "localhost");
            if mail.security == Security::None && !local {
                return wrong(
                    "mail.security: none would send reset links in the clear; use starttls or tls",
                );
            }
        }
        Ok(())
    }

    /// Where backups go.
    pub fn backups_in(&self, data: &Path) -> PathBuf {
        match &self.backup.dir {
            // A relative folder is meant from the data folder, not from wherever `serve` runs.
            Some(dir) => data.join(dir),
            None => data.join("backups"),
        }
    }

    /// The address printed in invite links and password reset links, without a trailing slash.
    pub fn address(&self) -> String {
        match &self.address {
            Some(address) => address.trim_end_matches('/').to_owned(),
            None => format!("https://{}", self.listen),
        }
    }
}

/// The first part of an address, as the browser sends it in the `Origin` header.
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
        assert_eq!(Config::parse("# empty\n").unwrap().keep.audit, 180);
        assert!(Config::parse("limits: { push: lots }\n").is_err());
    }

    #[test]
    fn an_origin_drops_the_path_and_the_default_port() {
        assert_eq!(origin("https://May.test:443/apivo/"), "https://may.test");
        assert_eq!(origin("https://10.0.0.1:8443"), "https://10.0.0.1:8443");
    }
}
