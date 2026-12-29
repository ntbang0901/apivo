use super::{super::*, Command, LONG_FLAGS, MULTI_LINE, QUOTES};
use crate::snippet::{
    form::encoded,
    option::{FOLLOW, INDENT_2, SPACES, TIMEOUT, TRIM},
    request::FORM,
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "apivo",
    language: "Shell",
    library: "apivo",
    highlight: "shell",
    options: &[
        MULTI_LINE, LONG_FLAGS, QUOTES, SPACES, INDENT_2, FOLLOW, TIMEOUT, TRIM,
    ],
    logins: &[
        "basic", "digest", "ntlm", "awsv4", "hawk", "oauth1", "jwt", "asap", "edgegrid",
    ],
    lacks: &[Gap::PartDetails],
    types_forms: true,
    joins_headers: false,
    write,
};

fn write(request: &SnippetRequest, chosen: &Chosen, code: &mut Code) {
    let mut apivo = Command::new("apivo send", chosen);
    apivo.head(&apivo.word(&request.method));
    apivo.head(&apivo.quote(&request.url));
    match &request.login {
        Some(login) if login.is("basic") => apivo.option("--user", "-u", &login.pair()),
        Some(login) => {
            apivo.push(format!("--auth {}", login.kind));
            let known = accepted(&login.kind);
            let given = |(name, value): &&(String, String)| {
                known.contains(&name.as_str()) && !value.is_empty()
            };
            for (name, value) in login.params.iter().filter(given) {
                apivo.option("--auth-param", "--auth-param", &format!("{name}={value}"));
            }
        }
        None => {}
    }
    for (name, value) in &request.headers {
        apivo.option("--header", "-H", &format!("{name}: {value}"));
    }
    match &request.body {
        SnippetBody::None => {}
        // Joined with an equals sign, since a body starting with "-" would be read as another flag.
        SnippetBody::Text(text) if text.starts_with('-') => apivo.joined("--body", text),
        SnippetBody::Text(text) => apivo.option("--body", "-d", &literal(text)),
        SnippetBody::File(path) => apivo.option("--body", "-d", &format!("@{path}")),
        // --form rejects an empty name or one containing an equals sign.
        SnippetBody::Form(fields)
            if fields
                .iter()
                .any(|(name, _)| name.is_empty() || name.contains('=')) =>
        {
            if request.header("content-type").is_none() {
                apivo.option("--header", "-H", &format!("Content-Type: {FORM}"));
            }
            apivo.joined("--body", &encoded(fields));
        }
        SnippetBody::Form(fields) => {
            apivo.push("--urlencoded");
            for (name, value) in fields {
                apivo.option("--form", "-F", &format!("{name}={}", literal(value)));
            }
        }
        SnippetBody::Multipart(parts) => {
            for part in parts {
                let value = match &part.content {
                    PartContent::Text(text) => literal(text),
                    PartContent::File { path, .. } => format!("@{path}"),
                };
                apivo.option("--form", "-F", &format!("{}={value}", part.name));
            }
        }
    }
    if !request.follow_redirects {
        apivo.push("--ignore-redirects");
    }
    if request.timeout_ms > 0 {
        apivo.push(format!("--timeout-request {}", request.timeout_ms));
    }
    if request.http2 {
        apivo.push("--http 2");
    }
    if !request.verify_tls {
        apivo.push(apivo.flag("--insecure", "-k"));
    }
    apivo.write(chosen, code);
}

/// Params `--auth-param` accepts. An unknown name fails the command, and collection files often carry some keys
/// only the app uses.
fn accepted(kind: &str) -> &'static [&'static str] {
    match kind {
        "digest" => &[
            "username",
            "password",
            "realm",
            "nonce",
            "algorithm",
            "qop",
            "nonceCount",
            "clientNonce",
            "opaque",
        ],
        "ntlm" => &["username", "password", "domain", "workstation"],
        "awsv4" => &[
            "accessKey",
            "secretKey",
            "sessionToken",
            "region",
            "service",
            "addAuthDataToQuery",
        ],
        "hawk" => &[
            "authId",
            "authKey",
            "algorithm",
            "app",
            "delegation",
            "extraData",
            "nonce",
            "timestamp",
            "includePayloadHash",
        ],
        "oauth1" => &[
            "consumerKey",
            "consumerSecret",
            "token",
            "tokenSecret",
            "signatureMethod",
            "privateKey",
            "callback",
            "verifier",
            "timestamp",
            "nonce",
            "version",
            "realm",
            "includeBodyHash",
            "addEmptyParamsToSign",
            "addParamsToHeader",
            "disableHeaderEncoding",
        ],
        "jwt" => &[
            "algorithm",
            "secret",
            "isSecretBase64Encoded",
            "privateKey",
            "payload",
            "header",
            "addTokenTo",
            "headerPrefix",
            "queryParamKey",
        ],
        "asap" => &[
            "alg",
            "kid",
            "privateKey",
            "iss",
            "sub",
            "aud",
            "exp",
            "claims",
        ],
        "edgegrid" => &[
            "accessToken",
            "clientToken",
            "clientSecret",
            "headersToSign",
            "baseURL",
            "maxBodySize",
            "nonce",
            "timestamp",
        ],
        _ => &[],
    }
}

/// Text starting with "@" is read as a file name; doubling it makes it text.
fn literal(text: &str) -> String {
    if text.starts_with('@') {
        format!("@{text}")
    } else {
        text.to_owned()
    }
}
