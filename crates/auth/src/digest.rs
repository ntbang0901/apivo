use openssl::hash::MessageDigest;
use s1post_core::{Auth, Request, Response};

use crate::{
    AuthError, SignContext, Verdict,
    challenge::{Challenge, challenges},
    crypto::{hash, hash_body, hex},
    params::{filled, required},
    simple::set_authorization,
};

/// Lần gửi gần nhất đã ký bằng gì.
#[derive(Default, PartialEq, Eq)]
enum Sent {
    #[default]
    Unsigned,
    /// Ký bằng realm và nonce người dùng đặt sẵn.
    Preset,
    /// Ký bằng nonce mà một request trước đã nhận được.
    Remembered,
    /// Ký bằng challenge của server.
    Answered,
}

#[derive(Default)]
struct Offer {
    realm: Option<String>,
    nonce: Option<String>,
    algorithm: Option<String>,
    qop: Option<String>,
    opaque: Option<String>,
}

/// Một phiên Digest: nhớ challenge và số lần đã dùng nonce.
#[derive(Default)]
pub struct Session {
    offer: Option<Offer>,
    sent: Sent,
    /// Request đang ký là request mới, còn challenge là của request trước.
    resumed: bool,
    /// Bộ realm và nonce đặt sẵn đã bị từ chối thì chỉ còn tin challenge của server.
    preset_failed: bool,
    rejected: bool,
    /// Nonce đang dùng và số đếm `nc` của lần gửi gần nhất.
    used: Option<(String, u32)>,
}

impl Session {
    /// Bắt đầu một request khác, ký luôn bằng nonce đã biết. Lần trước bị từ chối thì làm lại từ đầu.
    pub fn resume(&mut self) {
        if self.rejected || self.offer.is_none() {
            *self = Self::default();
        }
        self.resumed = self.offer.is_some();
    }

    pub fn sign(
        &mut self,
        auth: &Auth,
        request: &mut Request,
        context: &SignContext<'_>,
    ) -> Result<(), AuthError> {
        let username = required(auth, "username", "username")?;
        let password = filled(auth, "password").unwrap_or_default();
        let answering = self.offer.is_some();
        let preset_failed = self.preset_failed;
        let blank = Offer::default();
        let offer = self.offer.as_ref().unwrap_or(&blank);
        let pick = |key: &str, offered: &Option<String>| match filled(auth, key) {
            Some(own) if !preset_failed => Some(own),
            _ => offered.clone(),
        };
        let (Some(realm), Some(nonce)) = (pick("realm", &offer.realm), pick("nonce", &offer.nonce))
        else {
            // Chưa có gì để ký: gửi trần để server đưa challenge.
            return Ok(());
        };
        let algorithm = filled(auth, "algorithm")
            .or(offer.algorithm.clone())
            .unwrap_or("MD5".into());
        let (digest, session) = algorithm_digest(&algorithm).ok_or_else(|| {
            AuthError::Invalid(format!("thuật toán Digest không hỗ trợ: {algorithm}"))
        })?;
        let qop = filled(auth, "qop").or(offer.qop.clone());
        let qop = qop.as_deref().and_then(choose_qop);
        let opaque = pick("opaque", &offer.opaque).filter(|opaque| !opaque.is_empty());

        let count = match &self.used {
            Some((known, count)) if *known == nonce => count.wrapping_add(1),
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
        self.used = Some((nonce, count));
        self.sent = if std::mem::take(&mut self.resumed) {
            Sent::Remembered
        } else if answering {
            Sent::Answered
        } else {
            Sent::Preset
        };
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
        // Server xếp theo thứ tự ưa thích (RFC 7616 mục 3.7).
        let best = found
            .iter()
            .find(|c| {
                own.as_ref()
                    .is_some_and(|own| own.eq_ignore_ascii_case(&name(c)))
            })
            .or(found.iter().find(|c| algorithm_digest(&name(c)).is_some()));
        let Some(best) = best else {
            return Err(AuthError::Invalid(format!(
                "server đòi thuật toán Digest chưa hỗ trợ: {}",
                name(&found[0])
            )));
        };
        // Đã trả lời đúng challenge mà vẫn bị từ chối là sai mật khẩu, trừ khi server báo nonce
        // vừa hết hạn.
        let stale = best
            .get("stale")
            .is_some_and(|text| text.eq_ignore_ascii_case("true"));
        if self.sent == Sent::Answered && !stale {
            self.rejected = true;
            return Ok(Verdict::Done);
        }
        self.preset_failed |= self.sent != Sent::Unsigned;
        let text = |key: &str| best.get(key).map(str::to_string);
        self.offer = Some(Offer {
            realm: Some(text("realm").unwrap_or_default()),
            nonce: text("nonce"),
            algorithm: text("algorithm").filter(|name| !name.is_empty()),
            qop: text("qop"),
            opaque: text("opaque"),
        });
        Ok(Verdict::Resend)
    }
}

/// Hàm băm, và có phải bản `-sess` không.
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

/// Server đưa nhiều lựa chọn thì lấy `auth`, vì `auth-int` hay bị cài sai.
fn choose_qop(offered: &str) -> Option<&'static str> {
    let has = |wanted: &str| {
        offered
            .split([',', ' '])
            .any(|qop| qop.trim().eq_ignore_ascii_case(wanted))
    };
    ["auth", "auth-int"].into_iter().find(|qop| has(qop))
}
