use s1post_store::AuthDoc;
use serde_json::Value;

use crate::{
    Bundle,
    foreign::{auth, field_of, flag_of, no_auth},
};

/// `None` inherits from the parent, which is how Insomnia reads an empty section.
pub(super) fn read(value: &Value, at: &str, bundle: &mut Bundle) -> Option<AuthDoc> {
    let kind = field_of(value, "type");
    if kind.is_empty() {
        return None;
    }
    if flag_of(value, "disabled") == Some(true) && kind != "none" {
        bundle.note(
            at,
            format!("{kind} auth is disabled in Insomnia, so it was set to no auth"),
        );
        return no_auth();
    }
    let get = |key: &str| field_of(value, key);
    let found = match kind.as_str() {
        "none" => auth("none", []),
        "basic" | "digest" => auth(
            &kind,
            [("username", get("username")), ("password", get("password"))],
        ),
        "ntlm" => auth(
            "ntlm",
            [("username", get("username")), ("password", get("password"))],
        ),
        "bearer" => match get("prefix").as_str() {
            "" | "Bearer" => auth("bearer", [("token", get("token"))]),
            // The app's bearer type always writes the word `Bearer`.
            prefix => auth(
                "apikey",
                [
                    ("key", "Authorization".to_owned()),
                    ("value", format!("{prefix} {}", get("token"))),
                    ("in", "header".to_owned()),
                ],
            ),
        },
        "apikey" => match get("addTo").as_str() {
            "cookie" => auth(
                "apikey",
                [
                    ("key", "Cookie".to_owned()),
                    ("value", format!("{}={}", get("key"), get("value"))),
                    ("in", "header".to_owned()),
                ],
            ),
            to => auth(
                "apikey",
                [
                    ("key", get("key")),
                    ("value", get("value")),
                    (
                        "in",
                        if to == "queryParams" {
                            "query"
                        } else {
                            "header"
                        }
                        .to_owned(),
                    ),
                ],
            ),
        },
        "oauth2" => oauth2(value),
        "oauth1" => auth(
            "oauth1",
            [
                ("consumerKey", get("consumerKey")),
                ("consumerSecret", get("consumerSecret")),
                ("token", get("tokenKey")),
                ("tokenSecret", get("tokenSecret")),
                ("privateKey", get("privateKey")),
                ("signatureMethod", get("signatureMethod")),
                ("version", get("version")),
                ("nonce", get("nonce")),
                ("timestamp", get("timestamp")),
                ("callback", get("callback")),
                ("realm", get("realm")),
                ("verifier", get("verifier")),
            ],
        ),
        "hawk" => auth(
            "hawk",
            [
                ("authId", get("id")),
                ("authKey", get("key")),
                ("algorithm", get("algorithm")),
                ("extraData", get("ext")),
            ],
        ),
        "iam" => auth(
            "awsv4",
            [
                ("accessKey", get("accessKeyId")),
                ("secretKey", get("secretAccessKey")),
                ("sessionToken", get("sessionToken")),
                ("region", get("region")),
                ("service", get("service")),
            ],
        ),
        "asap" => auth(
            "asap",
            [
                ("iss", get("issuer")),
                ("sub", get("subject")),
                ("aud", get("audience")),
                ("kid", get("keyId")),
                ("privateKey", get("privateKey")),
                ("claims", get("additionalClaims")),
            ],
        ),
        other => {
            bundle.note(
                at,
                format!(
                    "auth type {other} is not supported; choose another on the Authorization tab"
                ),
            );
            return no_auth();
        }
    };
    Some(found)
}

fn oauth2(value: &Value) -> AuthDoc {
    let get = |key: &str| field_of(value, key);
    let grant = match get("grantType").as_str() {
        "authorization_code" if flag_of(value, "usePkce") == Some(true) => {
            "authorization_code_with_pkce"
        }
        "password" => "password_credentials",
        "" => "authorization_code",
        other => other,
    }
    .to_owned();
    let client = match flag_of(value, "credentialsInBody") {
        Some(true) => "body",
        _ => "header",
    };
    auth(
        "oauth2",
        [
            ("grant_type", grant),
            ("accessTokenUrl", get("accessTokenUrl")),
            ("authUrl", get("authorizationUrl")),
            ("clientId", get("clientId")),
            ("clientSecret", get("clientSecret")),
            ("scope", get("scope")),
            ("audience", get("audience")),
            ("resource", get("resource")),
            ("username", get("username")),
            ("password", get("password")),
            ("redirect_uri", get("redirectUrl")),
            ("state", get("state")),
            ("challengeAlgorithm", get("pkceMethod")),
            ("client_authentication", client.to_owned()),
            ("headerPrefix", get("tokenPrefix")),
            ("accessToken", get("accessToken")),
            ("addTokenTo", "header".to_owned()),
        ],
    )
}
