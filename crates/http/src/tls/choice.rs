use openssl::{
    error::ErrorStack,
    ssl::{SslContextBuilder, SslMethod, SslOptions, SslVersion, cipher_name},
};

use crate::{HttpError, TlsVersion};

const VERSIONS: [(TlsVersion, SslVersion, SslOptions); 4] = [
    (TlsVersion::Tls10, SslVersion::TLS1, SslOptions::NO_TLSV1),
    (
        TlsVersion::Tls11,
        SslVersion::TLS1_1,
        SslOptions::NO_TLSV1_1,
    ),
    (
        TlsVersion::Tls12,
        SslVersion::TLS1_2,
        SslOptions::NO_TLSV1_2,
    ),
    (
        TlsVersion::Tls13,
        SslVersion::TLS1_3,
        SslOptions::NO_TLSV1_3,
    ),
];

/// The versions and cipher suites to use, after merging the user's choices.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct Choice {
    /// On or off, in the order of `VERSIONS`.
    enabled: [bool; 4],
    /// Cipher suites for TLS 1.2 and below. Empty means the defaults.
    old: Vec<String>,
    /// Cipher suites for TLS 1.3. Empty means the defaults.
    new: Vec<String>,
    /// Allow short keys, SHA-1 and weak cipher suites.
    weak: bool,
}

impl Choice {
    pub fn new(disabled: &[TlsVersion], ciphers: &[String]) -> Result<Self, HttpError> {
        let mut enabled = VERSIONS.map(|(version, ..)| !disabled.contains(&version));
        if !enabled.contains(&true) {
            return Err(HttpError::InvalidRequest(
                "every TLS version is turned off".into(),
            ));
        }
        let (mut old, mut new) = (vec![], vec![]);
        for name in ciphers.iter().map(|c| c.trim()).filter(|c| !c.is_empty()) {
            let (name, is_new) = classify(name)?;
            if is_new { &mut new } else { &mut old }.push(name);
        }
        if !old.is_empty() || !new.is_empty() {
            // Picking suites of one group only must not leave the other silently on its defaults.
            enabled[..3].iter_mut().for_each(|e| *e &= !old.is_empty());
            enabled[3] &= !new.is_empty();
            if !enabled.contains(&true) {
                return Err(HttpError::InvalidRequest(
                    "the selected cipher suites cannot be used with the enabled TLS versions"
                        .into(),
                ));
            }
        }
        let modern = enabled[2] || enabled[3];
        Ok(Self {
            weak: !old.is_empty() || !new.is_empty() || !modern,
            enabled,
            old,
            new,
        })
    }

    pub fn apply(&self, context: &mut SslContextBuilder) -> Result<(), ErrorStack> {
        let versions = || VERSIONS.iter().zip(self.enabled);
        let on = || versions().filter(|(_, on)| *on).map(|((_, v, _), _)| *v);
        context.set_min_proto_version(on().next())?;
        context.set_max_proto_version(on().next_back())?;
        for ((_, _, off), _) in versions().filter(|(_, on)| !on) {
            context.set_options(*off);
        }
        if self.weak {
            context.set_security_level(0);
            // SSL_OP_LEGACY_SERVER_CONNECT: old servers do not know RFC 5746.
            context.set_options(SslOptions::from_bits_retain(0x4));
        }
        if !self.old.is_empty() {
            context.set_cipher_list(&self.old.join(":"))?;
        }
        if !self.new.is_empty() {
            context.set_ciphersuites(&self.new.join(":"))?;
        }
        Ok(())
    }
}

/// Checks a cipher suite name and maps IANA names to OpenSSL names. Also returns whether it is TLS 1.3.
fn classify(name: &str) -> Result<(String, bool), HttpError> {
    let unknown = || HttpError::InvalidRequest(format!("OpenSSL has no cipher suite \"{name}\""));
    if name.contains('\0') || name.contains(':') {
        return Err(unknown());
    }
    let is_new = name.starts_with("TLS_") && !name.contains("_WITH_");
    let name = match name.contains("_WITH_").then(|| cipher_name(name)) {
        Some("(NONE)") => return Err(unknown()),
        Some(converted) => converted.to_owned(),
        None => name.to_owned(),
    };
    // Entries such as !aNULL or @SECLEVEL=1 are not suites by themselves, so they cannot be checked alone.
    if !name.starts_with(['!', '-', '+', '@']) {
        let probe = SslContextBuilder::new(SslMethod::tls_client()).and_then(|mut context| {
            context.set_security_level(0);
            if is_new {
                context.set_ciphersuites(&name)
            } else {
                context.set_cipher_list(&name)
            }
        });
        probe.map_err(|_| unknown())?;
    }
    Ok((name, is_new))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choose(disabled: &[TlsVersion], ciphers: &[&str]) -> Result<Choice, String> {
        let ciphers: Vec<_> = ciphers.iter().map(|c| c.to_string()).collect();
        Choice::new(disabled, &ciphers).map_err(|e| e.to_string())
    }

    #[test]
    fn choosing_one_family_turns_the_other_off() {
        let old = choose(&[], &["ECDHE-RSA-AES128-SHA"]).unwrap();
        assert_eq!(old.enabled, [true, true, true, false]);
        let new = choose(&[], &["TLS_AES_128_GCM_SHA256"]).unwrap();
        assert_eq!(new.enabled, [false, false, false, true]);
        assert!(choose(&[TlsVersion::Tls13], &["TLS_AES_128_GCM_SHA256"]).is_err());
    }

    #[test]
    fn security_drops_only_when_the_user_asked_for_it() {
        use TlsVersion::*;
        assert!(!choose(&[], &[]).unwrap().weak);
        assert!(!choose(&[Tls10, Tls13], &[]).unwrap().weak);
        assert!(choose(&[Tls12, Tls13], &[]).unwrap().weak);
        assert!(choose(&[], &["AES128-SHA"]).unwrap().weak);
        assert!(choose(&[Tls10, Tls11, Tls12, Tls13], &[]).is_err());
    }

    #[test]
    fn unknown_names_are_reported_and_iana_names_converted() {
        assert!(choose(&[], &["NOPE-256"]).unwrap_err().contains("NOPE-256"));
        assert!(choose(&[], &["TLS_NOPE"]).unwrap_err().contains("TLS_NOPE"));
        let iana = choose(&[], &["TLS_ECDHE_RSA_WITH_AES_128_CBC_SHA"]).unwrap();
        assert_eq!(iana.old, ["ECDHE-RSA-AES128-SHA"]);
    }
}
