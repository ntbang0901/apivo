//! Turns app settings into the engine's network configuration.

use std::{path::Path, time::Duration};

use s1post_http::{CertSource, ClientCert, ClientConfig, ProxyConfig, ProxyKind, ProxyRule};
use s1post_runner::Limits;

use crate::{
    ApiError, App,
    settings::{AppSettings, ClientCertificate, ProxyMode, ProxySettings},
};

/// Where proxy and certificate file passwords are kept.
pub(crate) const SECRETS: &str = "settings";
pub(crate) const PROXY_PASSWORD: &str = "proxy";

pub(crate) fn client(app: &App, settings: &AppSettings) -> Result<ClientConfig, ApiError> {
    Ok(ClientConfig {
        extra_ca: settings.ca_files.iter().map(Into::into).collect(),
        client_certs: settings
            .certificates
            .iter()
            .filter(|cert| cert.enabled)
            .map(|cert| certificate(app, cert))
            .collect::<Result<_, _>>()?,
        key_log: Some(&settings.tls_key_log)
            .filter(|path| !path.is_empty())
            .map(Into::into),
        proxy: proxy(app, &settings.proxy)?,
        ..ClientConfig::default()
    })
}

pub(crate) fn limits(settings: &AppSettings) -> Limits {
    let millis = |value: u32| (value > 0).then(|| Duration::from_millis(value.into()));
    Limits {
        total: None,
        request: settings.send.timeout_ms.and_then(millis),
        script: millis(settings.script_timeout_ms),
    }
}

fn certificate(app: &App, cert: &ClientCertificate) -> Result<ClientCert, ApiError> {
    let is_pfx = Path::new(&cert.cert)
        .extension()
        .is_some_and(|kind| kind.eq_ignore_ascii_case("pfx") || kind.eq_ignore_ascii_case("p12"));
    Ok(ClientCert {
        matches: Some(cert.host.trim())
            .filter(|host| !host.is_empty())
            .map(str::to_owned)
            .into_iter()
            .collect(),
        source: if is_pfx {
            CertSource::Pfx((&cert.cert).into())
        } else {
            CertSource::Pem {
                cert: (&cert.cert).into(),
                key: Some(&cert.key)
                    .filter(|key| !key.is_empty())
                    .map(Into::into),
            }
        },
        passphrase: secret(app, &cert.id)?,
    })
}

fn proxy(app: &App, settings: &ProxySettings) -> Result<ProxyConfig, ApiError> {
    let system = settings.mode == ProxyMode::System;
    let mut config = ProxyConfig {
        rules: vec![],
        from_environment: system,
        from_system: system,
    };
    if settings.mode == ProxyMode::Custom && !settings.host.trim().is_empty() {
        config.rules.push(ProxyRule {
            matches: vec![],
            bypass: settings.bypass.clone(),
            kind: match settings.kind.as_str() {
                "socks4" => ProxyKind::Socks4,
                "socks4a" => ProxyKind::Socks4a,
                "socks5" => ProxyKind::Socks5,
                "socks5h" => ProxyKind::Socks5h,
                _ => ProxyKind::Http,
            },
            host: settings.host.trim().to_owned(),
            port: settings.port,
            username: Some(settings.username.clone()).filter(|name| !name.is_empty()),
            password: secret(app, PROXY_PASSWORD)?,
            tunnel: settings.tunnel,
        });
    }
    Ok(config)
}

/// Ask for the encryption key only when there is a saved password.
fn secret(app: &App, name: &str) -> Result<Option<String>, ApiError> {
    let saved = app.db().secrets(SECRETS)?;
    if !saved.iter().any(|row| row.name == name) {
        return Ok(None);
    }
    Ok(app.db().secret(app.key()?, SECRETS, name)?)
}
