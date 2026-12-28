use s1post_store::AuthDoc;
use serde_json::Value;

use crate::{
    Bundle,
    foreign::{auth, field_of, no_auth},
};

/// `None` inherits from the parent.
pub(super) fn read(value: &Value, at: &str, bundle: &mut Bundle) -> Option<AuthDoc> {
    if value.is_null() || value.as_str() == Some("inherit") {
        return None;
    }
    let kind = field_of(value, "type");
    // Some documentation puts the fields in a section named after the type.
    let inner = value
        .get(&kind)
        .filter(|one| one.is_object())
        .unwrap_or(value);
    let get = |key: &str| field_of(inner, key);
    let found = match kind.as_str() {
        "" | "inherit" => return None,
        "none" => auth("none", []),
        "bearer" => auth("bearer", [("token", get("token"))]),
        "basic" | "digest" => auth(
            &kind,
            [("username", get("username")), ("password", get("password"))],
        ),
        "ntlm" => auth(
            "ntlm",
            [
                ("username", get("username")),
                ("password", get("password")),
                ("domain", get("domain")),
            ],
        ),
        "apikey" => {
            let place = get("placement");
            let place = if place.starts_with("query") {
                "query"
            } else {
                "header"
            };
            auth(
                "apikey",
                [
                    ("key", get("key")),
                    ("value", get("value")),
                    ("in", place.to_owned()),
                ],
            )
        }
        "awsv4" => auth(
            "awsv4",
            [
                ("accessKey", get("accessKeyId")),
                ("secretKey", get("secretAccessKey")),
                ("sessionToken", get("sessionToken")),
                ("region", get("region")),
                ("service", get("service")),
                ("profile", get("profileName")),
            ],
        ),
        "oauth1" => auth(
            "oauth1",
            [
                ("consumerKey", get("consumerKey")),
                ("consumerSecret", get("consumerSecret")),
                ("token", get("accessToken")),
                ("tokenSecret", get("accessTokenSecret")),
                ("signatureMethod", get("signatureMethod")),
                ("privateKey", field_of(&inner["privateKey"], "value")),
                ("callback", get("callbackUrl")),
                ("verifier", get("verifier")),
                ("timestamp", get("timestamp")),
                ("nonce", get("nonce")),
                ("version", get("version")),
                ("realm", get("realm")),
            ],
        ),
        "oauth2" => {
            if has_extras(&inner["additionalParameters"]) {
                bundle.note(
                    at,
                    "extra OAuth 2.0 params were not converted; enter them again on the \
                     Authorization tab",
                );
            }
            oauth2(inner)
        }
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

/// A `.bru` file only says whether there is one, YAML and JSON files list them per call.
fn has_extras(value: &Value) -> bool {
    match value {
        Value::Bool(found) => *found,
        Value::Array(list) => !list.is_empty(),
        Value::Object(map) => map.values().any(has_extras),
        _ => false,
    }
}

fn oauth2(value: &Value) -> AuthDoc {
    let get = |key: &str| field_of(value, key);
    let credentials = &value["credentials"];
    let owner = &value["resourceOwner"];
    let pkce = &value["pkce"];
    let uses_pkce = pkce.is_object() && pkce["disabled"] != Value::Bool(true);
    let grant = match get("flow").as_str() {
        "resource_owner_password_credentials" => "password_credentials",
        "authorization_code" if uses_pkce => "authorization_code_with_pkce",
        "" => "authorization_code",
        flow => flow,
    }
    .to_owned();
    let client = match field_of(credentials, "placement").as_str() {
        "body" => "body",
        _ => "header",
    };
    let placement = &value["tokenConfig"]["placement"];
    let target = match placement.get("query") {
        Some(_) => "queryParams",
        None => "header",
    };
    auth(
        "oauth2",
        [
            ("grant_type", grant),
            ("accessTokenUrl", get("accessTokenUrl")),
            ("refreshTokenUrl", get("refreshTokenUrl")),
            ("authUrl", get("authorizationUrl")),
            ("redirect_uri", get("callbackUrl")),
            ("clientId", field_of(credentials, "clientId")),
            ("clientSecret", field_of(credentials, "clientSecret")),
            ("client_authentication", client.to_owned()),
            ("username", field_of(owner, "username")),
            ("password", field_of(owner, "password")),
            ("scope", get("scope")),
            ("state", get("state")),
            ("challengeAlgorithm", field_of(pkce, "method")),
            ("headerPrefix", field_of(placement, "header")),
            ("addTokenTo", target.to_owned()),
        ],
    )
}
