use openssl::hash::MessageDigest;
use s1post_core::{Auth, Request};

use crate::{
    AuthError, SignContext,
    crypto::{base64, hash_body, hmac},
    params::{filled, required},
    simple::set_authorization,
    time::seconds,
};

pub fn sign(
    auth: &Auth,
    request: &mut Request,
    context: &SignContext<'_>,
) -> Result<(), AuthError> {
    let id = required(auth, "authId", "Hawk Auth ID")?;
    let key = required(auth, "authKey", "Hawk Auth Key")?;
    let digest = match filled(auth, "algorithm").as_deref() {
        None | Some("sha256") => MessageDigest::sha256(),
        Some("sha1") => MessageDigest::sha1(),
        Some(other) => {
            return Err(AuthError::Invalid(format!(
                "Hawk chỉ có thuật toán sha1 và sha256, không có {other}"
            )));
        }
    };
    let timestamp = filled(auth, "timestamp").unwrap_or(seconds(context.now).to_string());
    let nonce = filled(auth, "nonce").unwrap_or_else(|| (context.nonce)(6));
    let ext = filled(auth, "extraData").unwrap_or_default();
    let app = filled(auth, "app");
    let dlg = filled(auth, "delegation").unwrap_or_default();
    let payload = if auth.flag("includePayloadHash") && !request.body.is_empty() {
        let before = format!("hawk.1.payload\n{}\n", media_type(request));
        base64(hash_body(
            digest,
            &request.body,
            None,
            before.as_bytes(),
            b"\n",
        )?)
    } else {
        String::new()
    };

    let mut text = format!(
        "hawk.1.header\n{timestamp}\n{nonce}\n{}\n{}\n{}\n{}\n{payload}\n{}\n",
        request.method.to_uppercase(),
        request.url.target(),
        request.url.host.to_lowercase(),
        request.url.effective_port(),
        ext.replace('\\', "\\\\").replace('\n', "\\n"),
    );
    if let Some(app) = &app {
        text += &format!("{app}\n{dlg}\n");
    }
    let mac = base64(hmac(digest, key.as_bytes(), text.as_bytes())?);

    let mut header = format!("Hawk id=\"{id}\", ts=\"{timestamp}\", nonce=\"{nonce}\"");
    let mut attribute = |name: &str, value: &str| {
        if !value.is_empty() {
            header += &format!(", {name}=\"{value}\"");
        }
    };
    attribute("hash", &payload);
    attribute("ext", &ext.replace('\\', "\\\\").replace('"', "\\\""));
    attribute("mac", &mac);
    if let Some(app) = &app {
        attribute("app", app);
        attribute("dlg", &dlg);
    }
    set_authorization(request, header);
    Ok(())
}

/// `Content-Type` không kèm tham số, viết thường, theo cách Hawk băm body.
fn media_type(request: &Request) -> String {
    let full = request.headers.get("Content-Type").unwrap_or("");
    full.split(';').next().unwrap_or("").trim().to_lowercase()
}
