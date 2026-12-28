use super::{super::*, Command, LONG_FLAGS, MULTI_LINE, QUOTES};
use crate::snippet::{
    form::encoded,
    option::{FOLLOW, INDENT_2, SPACES, TIMEOUT, TRIM},
    request::FORM,
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "s1post",
    language: "Shell",
    library: "s1post",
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
    let mut s1post = Command::new("s1post send", chosen);
    s1post.head(&s1post.word(&request.method));
    s1post.head(&s1post.quote(&request.url));
    match &request.login {
        Some(login) if login.is("basic") => s1post.option("--user", "-u", &login.pair()),
        Some(login) => {
            s1post.push(format!("--auth {}", login.kind));
            let known = accepted(&login.kind);
            let given = |(name, value): &&(String, String)| {
                known.contains(&name.as_str()) && !value.is_empty()
            };
            for (name, value) in login.params.iter().filter(given) {
                s1post.option("--auth-param", "--auth-param", &format!("{name}={value}"));
            }
        }
        None => {}
    }
    for (name, value) in &request.headers {
        s1post.option("--header", "-H", &format!("{name}: {value}"));
    }
    match &request.body {
        SnippetBody::None => {}
        // Joined with an equals sign, since a body starting with "-" would be read as another flag.
        SnippetBody::Text(text) if text.starts_with('-') => s1post.joined("--body", text),
        SnippetBody::Text(text) => s1post.option("--body", "-d", &literal(text)),
        SnippetBody::File(path) => s1post.option("--body", "-d", &format!("@{path}")),
        // --form rejects an empty name or one containing an equals sign.
        SnippetBody::Form(fields)
            if fields
                .iter()
                .any(|(name, _)| name.is_empty() || name.contains('=')) =>
        {
            if request.header("content-type").is_none() {
                s1post.option("--header", "-H", &format!("Content-Type: {FORM}"));
            }
            s1post.joined("--body", &encoded(fields));
        }
        SnippetBody::Form(fields) => {
            s1post.push("--urlencoded");
            for (name, value) in fields {
                s1post.option("--form", "-F", &format!("{name}={}", literal(value)));
            }
        }
        SnippetBody::Multipart(parts) => {
            for part in parts {
                let value = match &part.content {
                    PartContent::Text(text) => literal(text),
                    PartContent::File { path, .. } => format!("@{path}"),
                };
                s1post.option("--form", "-F", &format!("{}={value}", part.name));
            }
        }
    }
    if !request.follow_redirects {
        s1post.push("--ignore-redirects");
    }
    if request.timeout_ms > 0 {
        s1post.push(format!("--timeout-request {}", request.timeout_ms));
    }
    if request.http2 {
        s1post.push("--http 2");
    }
    if !request.verify_tls {
        s1post.push(s1post.flag("--insecure", "-k"));
    }
    s1post.write(chosen, code);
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
