//! TLS with OpenSSL: certificate checks, version and cipher choice, client certificates.

mod asked;
mod choice;
mod identity;
mod info;
mod reason;
mod roots;

use std::{
    collections::HashMap,
    fs::File,
    io::Write,
    net::IpAddr,
    pin::Pin,
    sync::{Arc, Mutex},
};

use openssl::{
    error::ErrorStack,
    hash::MessageDigest,
    ssl::{Ssl, SslContext, SslContextBuilder, SslMethod, SslMode, SslOptions, SslVerifyMode},
    x509::{X509, X509StoreContextRef, verify::X509CheckFlags},
};
use s1post_core::{TlsInfo, WireUrl};
use tokio_openssl::SslStream;

pub(crate) use reason::read_failure;

use crate::{
    ClientConfig, HttpError, SendOptions,
    net::{BoxIo, normalize},
    pattern::{Pattern, any_matches},
};
use choice::Choice;
use identity::Identity;

/// OpenSSL's default list without the post-quantum groups. Their keys make the ClientHello longer than
/// one TCP packet, and quite a few old servers then close the connection, now and then.
const GROUPS: &str = "X25519:P-256:X448:P-384:P-521:ffdhe2048:ffdhe3072";

/// Everything that makes two TLS connections differ. A connection is reused only when all of it matches.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct TlsKey {
    choice: Choice,
    identity: Option<usize>,
    verify: bool,
    pin: Option<[u8; 32]>,
    server_name: Option<String>,
    pub alpn: Alpn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Alpn {
    Http1,
    Http2,
    Both,
}

impl Alpn {
    fn wire(self) -> &'static [u8] {
        match self {
            Self::Http1 => b"\x08http/1.1",
            Self::Http2 => b"\x02h2",
            Self::Both => b"\x02h2\x08http/1.1",
        }
    }
}

fn fingerprint(ssl: &openssl::ssl::SslRef) -> Result<Option<[u8; 32]>, ErrorStack> {
    let Some(certificate) = ssl.peer_certificate() else {
        return Ok(None);
    };
    let digest = certificate.digest(MessageDigest::sha256())?;
    Ok((&*digest).try_into().ok())
}

pub(crate) struct Tls {
    extra_ca: Vec<X509>,
    identities: Vec<(Vec<Pattern>, Identity)>,
    key_log: Option<Arc<Mutex<File>>>,
    contexts: Mutex<HashMap<(Choice, Option<usize>), SslContext>>,
}

impl Tls {
    pub fn new(config: &ClientConfig) -> Result<Self, HttpError> {
        let mut extra_ca = vec![];
        for path in &config.extra_ca {
            extra_ca.extend(identity::read_certificates(path)?);
        }
        let mut identities = vec![];
        for cert in &config.client_certs {
            let patterns = cert.matches.iter().map(|m| Pattern::parse(m)).collect();
            identities.push((patterns, identity::load(cert)?));
        }
        let key_log = config.key_log.as_ref().map(|path| {
            // Whoever reads this file can decrypt the traffic.
            let mut options = File::options();
            options.create(true).append(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
            let file = options.open(path);
            file.map(|f| Arc::new(Mutex::new(f)))
                .map_err(|source| HttpError::File {
                    path: path.clone(),
                    source,
                })
        });
        Ok(Self {
            extra_ca,
            identities,
            key_log: key_log.transpose()?,
            contexts: Mutex::default(),
        })
    }

    pub fn key(
        &self,
        url: &WireUrl,
        options: &SendOptions,
        alpn: Alpn,
    ) -> Result<TlsKey, HttpError> {
        let mut candidates = self.identities.iter();
        Ok(TlsKey {
            choice: Choice::new(&options.disabled_tls, &options.ciphers)?,
            identity: candidates.position(|(patterns, _)| any_matches(patterns, url)),
            // The pin already names the exact certificate, so chain, name and expiry decide nothing.
            verify: options.verify_tls && options.pin.is_none(),
            pin: options.pin,
            server_name: options.server_name.clone(),
            alpn,
        })
    }

    pub async fn handshake(
        self: &Arc<Self>,
        io: BoxIo,
        host: &str,
        key: &TlsKey,
    ) -> Result<(SslStream<BoxIo>, TlsInfo), HttpError> {
        let name = key.server_name.clone().unwrap_or_else(|| normalize(host));
        let fail = |reason: String| HttpError::Tls {
            host: name.clone(),
            reason,
        };
        let context = self.context(key).await?;
        let first_error = Arc::new(Mutex::new(None));
        let ssl = self
            .session(&context, &name, key, first_error.clone())
            .map_err(|e| fail(reason::from_stack(&e)))?;
        let mut stream = SslStream::new(ssl, io).map_err(|e| fail(reason::from_stack(&e)))?;
        let result = Pin::new(&mut stream).connect().await;
        let verify_error = first_error.lock().ok().and_then(|mut e| e.take());
        if result.is_ok()
            && let Some(pin) = key.pin
        {
            let seen = fingerprint(stream.ssl()).map_err(|e| fail(reason::from_stack(&e)))?;
            if seen != Some(pin) {
                return Err(HttpError::WrongServer { seen });
            }
        }
        match (result, verify_error) {
            (Ok(()), verify_error) => {
                let info = info::describe(stream.ssl(), verify_error);
                Ok((stream, info))
            }
            (Err(_), Some(reason)) if key.verify => Err(fail(reason)),
            (Err(error), _) => Err(fail(reason::from_handshake(&error))),
        }
    }

    async fn context(self: &Arc<Self>, key: &TlsKey) -> Result<SslContext, HttpError> {
        let id = (key.choice.clone(), key.identity);
        let cached = |tls: &Self| tls.contexts.lock().ok()?.get(&id).cloned();
        if let Some(context) = cached(self) {
            return Ok(context);
        }
        let tls = self.clone();
        let (choice, identity) = id.clone();
        // The first read of the whole macOS CA store takes some tens of milliseconds.
        let built = tokio::task::spawn_blocking(move || tls.build(&choice, identity)).await;
        let context = built
            .map_err(|e| HttpError::Io(std::io::Error::other(e)))?
            .map_err(|e| HttpError::InvalidRequest(reason::from_stack(&e)))?;
        if let Ok(mut contexts) = self.contexts.lock() {
            contexts.insert(id, context.clone());
        }
        Ok(context)
    }

    fn build(&self, choice: &Choice, identity: Option<usize>) -> Result<SslContext, ErrorStack> {
        let mut context = SslContextBuilder::new(SslMethod::tls_client())?;
        context.set_mode(
            SslMode::AUTO_RETRY
                | SslMode::ENABLE_PARTIAL_WRITE
                | SslMode::ACCEPT_MOVING_WRITE_BUFFER
                | SslMode::RELEASE_BUFFERS,
        );
        // Many servers just close TCP instead of saying goodbye; the body length already tells if it is complete.
        context.set_options(SslOptions::IGNORE_UNEXPECTED_EOF | SslOptions::NO_COMPRESSION);
        context.set_groups_list(GROUPS)?;
        context.set_cert_store(roots::store(&self.extra_ca)?);
        choice.apply(&mut context)?;
        if let Some((_, identity)) = identity.and_then(|at| self.identities.get(at)) {
            identity.apply(&mut context)?;
        }
        if let Some(file) = self.key_log.clone() {
            context.set_keylog_callback(move |_, line| {
                if let Ok(mut file) = file.lock() {
                    let _ = file.write_all(format!("{line}\n").as_bytes());
                }
            });
        }
        Ok(context.build())
    }

    fn session(
        &self,
        context: &SslContext,
        name: &str,
        key: &TlsKey,
        first_error: Arc<Mutex<Option<String>>>,
    ) -> Result<Ssl, ErrorStack> {
        let mut ssl = Ssl::new(context)?;
        asked::watch(&mut ssl)?;
        ssl.set_alpn_protos(key.alpn.wire())?;
        let address = name.split('%').next().unwrap_or(name).parse::<IpAddr>();
        match address {
            Ok(ip) => ssl.param_mut().set_ip(ip)?,
            Err(_) => {
                ssl.set_hostname(name)?;
                let param = ssl.param_mut();
                param.set_hostflags(X509CheckFlags::NO_PARTIAL_WILDCARDS);
                param.set_host(name)?;
            }
        }
        let verify = key.verify;
        let mode = if verify {
            SslVerifyMode::PEER
        } else {
            SslVerifyMode::NONE
        };
        let name = name.to_owned();
        ssl.set_verify_callback(mode, move |ok, chain: &mut X509StoreContextRef| {
            if !ok && let Ok(mut first) = first_error.lock() {
                first.get_or_insert_with(|| reason::from_chain(chain, &name));
            }
            ok || !verify
        });
        Ok(ssl)
    }
}
