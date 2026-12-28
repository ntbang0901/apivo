//! Which auth fields are used. Imported files often carry fields of other methods, and asking for their
//! values only bothers the user.

use s1post_core::Auth;
use s1post_oauth::{Grant, Jwt, KIND as OAUTH2};

use super::{aws::aws_profile_of, moment::now};

/// OAuth 2 fields that appear in the request itself. The rest are only for getting a token.
const OAUTH2_SENT: [&str; 3] = ["headerPrefix", "addTokenTo", "tokenType"];
const PASTED: &str = "accessToken";

/// Only in the address of the sign-in page the browser opens.
const PAGE: [&str; 3] = ["authUrl", "authRequestParams", "state"];

/// Not touched when keys come from a profile.
const AWS_KEYS: [&str; 3] = ["accessKey", "secretKey", "sessionToken"];

/// A token pasted in the file wins unless it is certainly expired.
pub(super) fn usable_paste(auth: &Auth) -> Option<String> {
    let token = auth.text(PASTED)?;
    let expiry = Jwt::decode(&token).and_then(|jwt| jwt.expires_at());
    let is_usable = !token.trim().is_empty() && expiry.is_none_or(|at| at > now());
    is_usable.then_some(token)
}

/// The token only exists after a person signs in through the browser.
pub(crate) fn needs_person(auth: &Auth) -> bool {
    auth.kind == OAUTH2
        && usable_paste(auth).is_none()
        && grant_of(auth).is_some_and(Grant::needs_person)
}

/// Keeps only the fields needed to send the request, getting a token first included.
pub(crate) fn keep_used(auth: &mut Auth) {
    if auth.kind == OAUTH2 {
        let is_pasted = usable_paste(auth).is_some();
        let grant = grant_of(auth).filter(|_| !is_pasted);
        auth.params.retain(|name, _| {
            is_sent(name, is_pasted) || grant.is_some_and(|grant| grant.uses(name))
        });
    } else if aws_profile_of(auth).is_some() {
        auth.params
            .retain(|name, _| !AWS_KEYS.contains(&name.as_str()));
    }
}

/// Fields that appear in the request itself. `resolved` is this auth after substitution.
pub(crate) fn keep_sent(auth: &Auth, resolved: &Auth) -> Auth {
    let mut auth = auth.clone();
    if auth.kind == OAUTH2 {
        let is_pasted = usable_paste(resolved).is_some();
        auth.params.retain(|name, _| is_sent(name, is_pasted));
    } else {
        keep_used(&mut auth);
    }
    auth
}

/// Fields that go to the token provider. `resolved` is this auth after substitution.
pub(crate) fn keep_login(auth: &Auth, resolved: &Auth) -> Auth {
    let grant = grant_of(resolved).filter(|_| auth.kind == OAUTH2);
    let mut auth = auth.clone();
    auth.params.retain(|name, _| {
        let is_elsewhere = is_sent(name, true) || PAGE.contains(&name.as_str());
        !is_elsewhere && grant.is_some_and(|grant| grant.uses(name))
    });
    auth
}

fn is_sent(name: &str, is_pasted: bool) -> bool {
    OAUTH2_SENT.contains(&name) || name == PASTED && is_pasted
}

fn grant_of(auth: &Auth) -> Option<Grant> {
    Grant::read(auth.text("grant_type")?.trim())
}

/// Auth without the pasted token, to use the token settings next to it.
pub(crate) fn without_paste(auth: &Auth) -> Auth {
    let mut auth = auth.clone();
    auth.params.remove(PASTED);
    auth
}
