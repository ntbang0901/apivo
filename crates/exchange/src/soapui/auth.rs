//! Thông tin đăng nhập ghi trong request và các hồ sơ OAuth 2.0 của project.

use s1post_store::AuthDoc;
use serde_json::{Map, Value};

use crate::{legacy::variables::Variables, xml::Element};

fn auth(kind: &str, params: impl IntoIterator<Item = (&'static str, String)>) -> AuthDoc {
    let params: Map<String, Value> = params
        .into_iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(key, value)| (key.to_owned(), value.into()))
        .collect();
    AuthDoc {
        kind: kind.into(),
        params,
    }
}

/// Giá trị bí mật thành biến bí mật; `{{biến}}` thì giữ nguyên.
fn secret(variables: &mut Variables, name: &str, value: &str) -> String {
    if value.is_empty() || value.contains("{{") {
        return value.to_owned();
    }
    format!("{{{{{}}}}}", variables.secret(name, value))
}

/// `<credentials>` của một request, `None` khi request không đăng nhập.
pub fn credentials(
    node: &Element,
    project: &Element,
    expand: &mut dyn FnMut(&str) -> String,
    variables: &mut Variables,
) -> Option<AuthDoc> {
    let mut text = |name: &str| expand(node.child_text(name).trim());
    let username = text("username");
    let password = text("password");
    let domain = text("domain");
    let way = node.child_text("authType");
    let profile = node.child_text("selectedAuthProfile");
    if way.starts_with("OAuth 2") {
        return oauth2(project, profile.trim(), expand, variables);
    }
    if username.is_empty() && password.is_empty() {
        return None;
    }
    let password = secret(variables, "password", &password);
    let params = [("username", username), ("password", password)];
    Some(if way.starts_with("NTLM") || way.starts_with("SPNEGO") {
        auth("ntlm", params.into_iter().chain([("domain", domain)]))
    } else {
        auth("basic", params)
    })
}

fn oauth2(
    project: &Element,
    name: &str,
    expand: &mut dyn FnMut(&str) -> String,
    variables: &mut Variables,
) -> Option<AuthDoc> {
    let profiles = project.child("oAuth2ProfileContainer")?;
    let profile = profiles
        .children_named("oAuth2Profile")
        .find(|one| one.child_text("name").trim() == name)
        .or_else(|| profiles.child("oAuth2Profile"))?;
    let mut text = |key: &str| expand(profile.child_text(key).trim());
    let grant = match text("oAuth2Flow").as_str() {
        "CLIENT_CREDENTIALS_GRANT" => "client_credentials",
        "RESOURCE_OWNER_PASSWORD_CREDENTIALS" => "password_credentials",
        "IMPLICIT_GRANT" => "implicit",
        _ => "authorization_code",
    };
    let scope = text("scope");
    let client_id = text("clientID");
    let access_token_url = text("accessTokenURI");
    let auth_url = text("authorizationURI");
    let redirect = text("redirectURI");
    let client_secret = text("clientSecret");
    let token = text("accessToken");
    let username = text("resourceOwnerName");
    let password = text("resourceOwnerPassword");
    Some(auth(
        "oauth2",
        [
            ("grant_type", grant.to_owned()),
            ("clientId", client_id),
            (
                "clientSecret",
                secret(variables, "client_secret", &client_secret),
            ),
            ("accessTokenUrl", access_token_url),
            ("authUrl", auth_url),
            ("redirect_uri", redirect),
            ("scope", scope),
            ("username", username),
            ("password", secret(variables, "password", &password)),
            ("accessToken", secret(variables, "token", &token)),
            ("addTokenTo", "header".to_owned()),
        ],
    ))
}
