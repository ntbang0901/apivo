//! `server.yaml` during setup: built from the flags, or read from a file the owner already wrote.

use std::path::Path;

use super::Options;
use crate::{
    config::{self, Config, TlsMode},
    data::open,
    door::error::Trouble,
};

fn flags_given(options: &Options) -> bool {
    options.listen.is_some()
        || options.address.is_some()
        || options.tls.is_some()
        || options.certificate.is_some()
        || options.key.is_some()
        || !options.trusted_proxies.is_empty()
}

pub fn of(options: &Options) -> Result<Config, Trouble> {
    if options.data.join(config::FILE).exists() {
        if flags_given(options) {
            return Err(Trouble::invalid(
                "the folder already has a server.yaml: edit that file, or delete it and run again \
                    with the flags",
            ));
        }
        return Config::load(&options.data);
    }
    let defaults = Config::default();
    let config = Config {
        listen: options.listen.unwrap_or(defaults.listen),
        address: options.address.clone(),
        tls: options.tls.unwrap_or_default(),
        certificate: options.certificate.clone(),
        key: options.key.clone(),
        trusted_proxies: options.trusted_proxies.clone(),
        ..defaults
    };
    config.check()?;
    if config.address.is_none() && config.listen.ip().is_unspecified() {
        return Err(Trouble::invalid(
            "listening on every address also needs --address, the address others use to reach the \
                server",
        ));
    }
    Ok(config)
}

/// Write only what the user chose; the rest are defaults recorded as comments.
pub fn write(options: &Options, data: &Path) -> Result<(), Trouble> {
    let path = data.join(config::FILE);
    if path.exists() {
        return Ok(());
    }
    // A JSON string is also a valid YAML string.
    let quoted = |text: &str| serde_json::Value::from(text).to_string();
    let mut text = String::from(
        "# apivo-server configuration. Restart the server after editing.\n\
         # Defaults: listen 127.0.0.1:8443, tls self,\n\
         # keep { history: 90, audit: 180 }, session { idleDays: 30, maxDays: 180 },\n\
         # limits { push: 8MB, blob: 100MB }\n\
         # mail { host, port: 587, security: starttls, user, passwordFile, from }: unset, so no mail\n",
    );
    if let Some(listen) = options.listen {
        text += &format!("listen: {}\n", quoted(&listen.to_string()));
    }
    if let Some(address) = &options.address {
        text += &format!("address: {}\n", quoted(address));
    }
    if let Some(mode) = options.tls {
        let mode = match mode {
            TlsMode::SelfSigned => "self",
            TlsMode::Files => "files",
            TlsMode::Proxy => "proxy",
        };
        text += &format!("tls: {mode}\n");
    }
    for (name, file) in [("certificate", &options.certificate), ("key", &options.key)] {
        if let Some(file) = file {
            text += &format!("{name}: {}\n", quoted(&file.display().to_string()));
        }
    }
    if !options.trusted_proxies.is_empty() {
        let list: Vec<String> = options
            .trusted_proxies
            .iter()
            .map(|ip| quoted(&ip.to_string()))
            .collect();
        text += &format!("trustedProxies: [{}]\n", list.join(", "));
    }
    Ok(open::private_file(&path, text.as_bytes())?)
}
