//! Authorization typed on the command line: `-u`, `--bearer`, `--auth`.

use anyhow::{Result, bail};
use s1post_core::Auth;

use crate::{args::SendArgs, problem};

/// Authorization types and their parameter names, as in a collection file.
const AUTH_KINDS: [(&str, &[&str]); 12] = [
    ("basic", &["username", "password"]),
    ("bearer", &["token"]),
    ("apikey", &["key", "value", "in"]),
    (
        "oauth2",
        &[
            "accessToken",
            "tokenType",
            "addTokenTo",
            "headerPrefix",
            "grant_type",
            "accessTokenUrl",
            "refreshTokenUrl",
            "clientId",
            "clientSecret",
            "client_authentication",
            "scope",
            "username",
            "password",
            "audience",
            "resource",
            "useTokenType",
            "disableRetryRequest",
        ],
    ),
    (
        "digest",
        &[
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
    ),
    ("ntlm", &["username", "password", "domain", "workstation"]),
    (
        "awsv4",
        &[
            "accessKey",
            "secretKey",
            "sessionToken",
            "region",
            "service",
            "addAuthDataToQuery",
        ],
    ),
    (
        "hawk",
        &[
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
    ),
    (
        "oauth1",
        &[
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
    ),
    (
        "jwt",
        &[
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
    ),
    (
        "asap",
        &[
            "alg",
            "kid",
            "privateKey",
            "iss",
            "sub",
            "aud",
            "exp",
            "claims",
        ],
    ),
    (
        "edgegrid",
        &[
            "accessToken",
            "clientToken",
            "clientSecret",
            "headersToSign",
            "baseURL",
            "maxBodySize",
            "nonce",
            "timestamp",
        ],
    ),
];

pub fn auth(args: &SendArgs) -> Result<Option<Auth>> {
    if let Some(user) = &args.user {
        let (name, password) = user.split_once(':').unwrap_or((user, ""));
        let auth = Auth::new("basic").with("username", name);
        return Ok(Some(auth.with("password", password)));
    }
    if let Some(token) = &args.bearer {
        return Ok(Some(Auth::new("bearer").with("token", token.as_str())));
    }
    let Some(kind) = &args.auth else {
        return Ok(None);
    };
    let known = AUTH_KINDS
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(kind));
    let Some((kind, names)) = known else {
        let kind = problem::typed(kind);
        let kinds: Vec<_> = AUTH_KINDS.iter().map(|(name, _)| *name).collect();
        bail!(
            "unknown authorization type \"{kind}\". Available: {}",
            kinds.join(", ")
        );
    };
    let mut auth = Auth::new(*kind);
    for (name, value) in &args.auth_param {
        if !names.contains(&name.as_str()) {
            let name = problem::typed(name);
            bail!(
                "{kind} has no parameter \"{name}\". Available: {}",
                names.join(", ")
            );
        }
        auth = auth.with(name, value.as_str());
    }
    Ok(Some(auth))
}
