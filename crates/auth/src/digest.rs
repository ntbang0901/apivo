use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use openssl::hash::MessageDigest;
use s1post_core::{Auth, Request, Response};

use crate::{
    AuthError, SignContext, Verdict,
    challenge::{Challenge, challenges},
    crypto::{hash, hash_body, hex},
    params::{filled, required},
    simple::set_authorization,
};

/// What the last send was signed with.
#[derive(Default, PartialEq, Eq)]
enum Sent {
    #[default]
    Unsigned,
    /// Signed with the realm and nonce the user set in advance.
    Preset,
    /// Signed with the nonce an earlier request received.
    Remembered,
    /// Signed with the server's challenge.
    Answered,
}

#[derive(Clone, Default)]
struct Offer {
    realm: Option<String>,
    nonce: Option<String>,
    algorithm: Option<String>,
    qop: Option<String>,
    opaque: Option<String>,
}

/// A Digest login shared by several requests, so later ones need not be challenged again.
#[derive(Clone, Default)]
pub struct DigestMemory(Arc<Mutex<Known>>);

#[derive(Default)]
struct Known {
    /// The latest challenge received.
    offer: Option<Offer>,
    /// Once the preset realm and nonce are rejected, only the server's challenge is trusted.
    preset_failed: bool,
    /// The last nonce signed with and its `nc` counter.
    used: Option<(String, u32)>,
}

impl DigestMemory {
    fn lock(&self) -> MutexGuard<'_, Known> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The login of one request. Anything true only for this request must stay outside `memory`: requests sent at
/// the same time share it.
#[derive(Default)]
pub struct Session {
    pub memory: DigestMemory,
    /// The challenge this very request received.
    offer: Option<Offer>,
    sent: Sent,
}

impl Session {
    pub fn has_signed(&self) -> bool {
        self.sent != Sent::Unsigned
    }

    pub fn sign(
        &mut self,
        auth: &Auth,
        request: &mut Request,
        context: &SignContext<'_>,
    ) -> Result<(), AuthError> {
        let username = required(auth, "username", "username")?;
        let password = filled(auth, "password").unwrap_or_default();
        let mut known = self.memory.lock();
        let preset_failed = known.preset_failed;
        let (offer, sent) = match (&self.offer, &known.offer) {
            (Some(own), _) => (own.clone(), Sent::Answered),
            (None, Some(earlier)) => (earlier.clone(), Sent::Remembered),
            (None, None) => (Offer::default(), Sent::Preset),
        };
        let pick = |key: &str, offered: &Option<String>| match filled(auth, key) {
            Some(own) if !preset_failed => Some(own),
            _ => offered.clone(),
        };
        let (Some(realm), Some(nonce)) = (pick("realm", &offer.realm), pick("nonce", &offer.nonce))
        else {
            // Nothing to sign yet: send bare so the server gives a challenge.
            return Ok(());
        };
        let algorithm = filled(auth, "algorithm")
            .or(offer.algorithm.clone())
            .unwrap_or("MD5".into());
        let (digest, session) = algorithm_digest(&algorithm).ok_or_else(|| {
            AuthError::Invalid(format!("unsupported Digest algorithm: {algorithm}"))
        })?;
        let qop = filled(auth, "qop").or(offer.qop.clone());
        let qop = qop.as_deref().and_then(choose_qop);
        let opaque = pick("opaque", &offer.opaque).filter(|opaque| !opaque.is_empty());

        let count = match &known.used {
            Some((used, count)) if *used == nonce => count.wrapping_add(1),
            _ if preset_failed => 1,
            _ => filled(auth, "nonceCount")
                .and_then(|text| u32::from_str_radix(text.trim(), 16).ok())
                .unwrap_or(1),
        };
        let nc = format!("{count:08x}");
        let cnonce = filled(auth, "clientNonce").unwrap_or_else(|| (context.nonce)(8));

        let h = |text: String| Ok::<_, AuthError>(hex(&hash(digest, text.as_bytes())?));
        let mut ha1 = h(format!("{username}:{realm}:{password}"))?;
        if session {
            ha1 = h(format!("{ha1}:{nonce}:{cnonce}"))?;
        }
        let uri = request.url.target();
        let mut a2 = format!("{}:{uri}", request.method.to_uppercase());
        if qop == Some("auth-int") {
            a2 += ":";
            a2 += &hex(&hash_body(digest, &request.body, None, b"", b"")?);
        }
        let ha2 = h(a2)?;
        let answer = match qop {
            Some(qop) => h(format!("{ha1}:{nonce}:{nc}:{cnonce}:{qop}:{ha2}"))?,
            None => h(format!("{ha1}:{nonce}:{ha2}"))?,
        };

        let shown = username.replace('\\', "\\\\").replace('"', "\\\"");
        let mut header = format!(
            "Digest username=\"{shown}\", realm=\"{realm}\", nonce=\"{nonce}\", uri=\"{uri}\", \
             algorithm=\"{algorithm}\""
        );
        if let Some(qop) = qop {
            header += &format!(", qop={qop}, nc={nc}");
        }
        if qop.is_some() || session {
            header += &format!(", cnonce=\"{cnonce}\"");
        }
        header += &format!(", response=\"{answer}\"");
        if let Some(opaque) = opaque {
            header += &format!(", opaque=\"{opaque}\"");
        }
        set_authorization(request, header);
        known.used = Some((nonce, count));
        self.sent = sent;
        Ok(())
    }

    pub fn review(&mut self, auth: &Auth, response: &Response) -> Result<Verdict, AuthError> {
        let found: Vec<Challenge> = challenges(response)
            .into_iter()
            .filter(|challenge| challenge.scheme == "digest" && challenge.get("nonce").is_some())
            .collect();
        if found.is_empty() || filled(auth, "username").is_none() {
            return Ok(Verdict::Done);
        }
        let own = filled(auth, "algorithm");
        let name = |challenge: &Challenge| challenge.get("algorithm").unwrap_or("MD5").to_string();
        // Servers list them in order of preference (RFC 7616 section 3.7).
        let best = found
            .iter()
            .find(|c| {
                own.as_ref()
                    .is_some_and(|own| own.eq_ignore_ascii_case(&name(c)))
            })
            .or(found.iter().find(|c| algorithm_digest(&name(c)).is_some()));
        let Some(best) = best else {
            return Err(AuthError::Invalid(format!(
                "the server requires an unsupported Digest algorithm: {}",
                name(&found[0])
            )));
        };
        // Having answered the challenge correctly and still being rejected means a wrong password, unless the
        // server says the nonce just expired.
        let stale = best
            .get("stale")
            .is_some_and(|text| text.eq_ignore_ascii_case("true"));
        let mut known = self.memory.lock();
        if self.sent == Sent::Answered && !stale {
            // The next request starts over.
            *known = Known::default();
            return Ok(Verdict::Done);
        }
        known.preset_failed |= self.sent != Sent::Unsigned;
        let text = |key: &str| best.get(key).map(str::to_string);
        let offer = Offer {
            realm: Some(text("realm").unwrap_or_default()),
            nonce: text("nonce"),
            algorithm: text("algorithm").filter(|name| !name.is_empty()),
            qop: text("qop"),
            opaque: text("opaque"),
        };
        known.offer = Some(offer.clone());
        self.offer = Some(offer);
        Ok(Verdict::Resend)
    }
}

/// The hash function, and whether it is the `-sess` variant.
fn algorithm_digest(name: &str) -> Option<(MessageDigest, bool)> {
    let name = name.to_ascii_uppercase();
    let (plain, session) = match name.strip_suffix("-SESS") {
        Some(plain) => (plain, true),
        None => (name.as_str(), false),
    };
    let digest = match plain {
        "" | "MD5" => MessageDigest::md5(),
        "SHA-256" => MessageDigest::sha256(),
        "SHA-512-256" => MessageDigest::from_name("SHA512-256")?,
        _ => return None,
    };
    Some((digest, session))
}

/// When the server offers several, take `auth`, because `auth-int` is often implemented wrong.
fn choose_qop(offered: &str) -> Option<&'static str> {
    let has = |wanted: &str| {
        offered
            .split([',', ' '])
            .any(|qop| qop.trim().eq_ignore_ascii_case(wanted))
    };
    ["auth", "auth-int"].into_iter().find(|qop| has(qop))
}
