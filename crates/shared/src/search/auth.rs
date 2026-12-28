//! Which authorization fields hold text the user typed, and which must be masked.

/// Parameters chosen from a fixed list. The user types nothing there, so they are neither searched
/// nor replaced.
const CHOICES: [&str; 15] = [
    "in",
    "addTokenTo",
    "signatureMethod",
    "algorithm",
    "alg",
    "grant_type",
    "client_authentication",
    "challengeAlgorithm",
    "useTokenType",
    "autoRefresh",
    "disableRetryRequest",
    "tokenType",
    "source",
    "lifetime",
    // The ID of the sign-in request; the user only sees its name.
    "request",
];

/// The fields of each authorization type that are typed into, as in the editor.
const PARAMS: [(&str, &[&str]); 13] = [
    ("bearer", &["token"]),
    ("basic", &["username", "password"]),
    ("apikey", &["key", "value"]),
    (
        "oauth2",
        &[
            "accessToken",
            "headerPrefix",
            "tokenName",
            "authUrl",
            "accessTokenUrl",
            "refreshTokenUrl",
            "deviceAuthUrl",
            "redirect_uri",
            "clientId",
            "clientSecret",
            "username",
            "password",
            "scope",
            "state",
            "audience",
            "resource",
            "code_verifier",
            "authRequestParams",
            "tokenRequestParams",
            "refreshRequestParams",
        ],
    ),
    (
        "loginRequest",
        &[
            "path",
            "minutes",
            "expiresPath",
            "headerName",
            "headerPrefix",
            "queryName",
        ],
    ),
    (
        "oauth1",
        &[
            "consumerKey",
            "consumerSecret",
            "privateKey",
            "token",
            "tokenSecret",
            "callback",
            "verifier",
            "timestamp",
            "nonce",
            "version",
            "realm",
        ],
    ),
    (
        "jwt",
        &[
            "secret",
            "privateKey",
            "payload",
            "headerPrefix",
            "queryParamKey",
            "header",
        ],
    ),
    (
        "digest",
        &[
            "username",
            "password",
            "realm",
            "nonce",
            "qop",
            "nonceCount",
            "clientNonce",
            "opaque",
        ],
    ),
    (
        "awsv4",
        &[
            "profile",
            "accessKey",
            "secretKey",
            "region",
            "service",
            "sessionToken",
        ],
    ),
    (
        "hawk",
        &[
            "authId",
            "authKey",
            "user",
            "nonce",
            "timestamp",
            "extraData",
            "app",
            "delegation",
        ],
    ),
    ("ntlm", &["username", "password", "domain", "workstation"]),
    (
        "edgegrid",
        &[
            "accessToken",
            "clientToken",
            "clientSecret",
            "baseURL",
            "headersToSign",
            "maxBodySize",
            "nonce",
            "timestamp",
        ],
    ),
    (
        "asap",
        &["iss", "aud", "kid", "privateKey", "sub", "claims", "exp"],
    ),
];

/// Authorization types the app can edit and send, apart from "none".
pub fn kinds() -> impl Iterator<Item = &'static str> {
    PARAMS.iter().map(|(kind, _)| *kind)
}

/// After switching authorization type, the previous type's fields stay in the file but show
/// nowhere. An unknown field cannot be assigned to a type for sure, so it is still searched.
fn is_left_over(kind: &str, name: &str) -> bool {
    let is_known = PARAMS.iter().any(|(own, _)| *own == kind);
    let mut owners = PARAMS.iter().filter(|(_, names)| names.contains(&name));
    is_known && owners.clone().next().is_some() && owners.all(|(own, _)| *own != kind)
}

/// A field currently shown in the editor that can be typed into.
pub fn is_typed(kind: &str, name: &str) -> bool {
    !CHOICES.contains(&name) && !is_left_over(kind, name)
}

/// A table of extra parameters, each row with `key` and `value`.
pub fn is_table(name: &str) -> bool {
    name.ends_with("RequestParams")
}

pub fn is_secret(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let endings = [
        "token",
        "secret",
        "password",
        "key",
        "assertion",
        "code",
        "verifier",
    ];
    // The key name in API key, Hawk and EdgeGrid is the public part.
    let public = ["key", "accesskey", "consumerkey", "queryparamkey"].contains(&name.as_str());
    // `value` is the secret of the API key type, and unknown types often use the name too.
    name == "value" || (!public && endings.iter().any(|ending| name.ends_with(ending)))
}
