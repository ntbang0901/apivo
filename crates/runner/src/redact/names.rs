//! Guesses which field holds a secret from its name. Headers, URLs, bodies, variables and `.env` files
//! share this list.

/// Matched against the end of the name without punctuation, so `userPassword` and `x-api-key` both match.
const ENDINGS: [&str; 35] = [
    "password",
    "passwd",
    "passphrase",
    "passcode",
    "secret",
    "token",
    "jwt",
    "credential",
    "authorization",
    "cookie",
    "signature",
    "hmac",
    "assertion",
    "sessionid",
    "devicecode",
    "sessionkey",
    "accesskey",
    "secretaccesskey",
    "accesskeyid",
    "apikey",
    "authkey",
    "secretkey",
    "privatekey",
    "signingkey",
    "signkey",
    "encryptionkey",
    "masterkey",
    "subscriptionkey",
    "functionkey",
    "functionskey",
    "applicationkey",
    "appkey",
    "sharedkey",
    "matkhau",
    "mậtkhẩu",
];

/// Too short to match as a suffix (`bypass`, `spin`), so they must stand as a word.
const WORDS: [&str; 12] = [
    "bearer", "pass", "pwd", "pw", "pin", "otp", "sid", "sig", "cvv", "cvc", "session", "pat",
];

/// Also ends in "token" but only fetches the next page.
const HARMLESS: [&str; 5] = [
    "pagetoken",
    "nexttoken",
    "continuationtoken",
    "synctoken",
    "canceltoken",
];

/// Right before `tokens` the name is a count: `max_tokens`, `prompt_tokens` of language model APIs.
/// Plurals only, since `new_token` or `input_token` may still be a key.
const COUNTED: [&str; 21] = [
    "max",
    "min",
    "num",
    "total",
    "prompt",
    "completion",
    "input",
    "output",
    "reasoning",
    "thinking",
    "cached",
    "prediction",
    "budget",
    "context",
    "text",
    "audio",
    "image",
    "generated",
    "used",
    "remaining",
    "creation",
];

/// Follow the real name without changing its meaning: `password_confirmation`, `tokenValue`.
const TAILS: [&str; 10] = [
    "confirm",
    "confirmation",
    "confirmed",
    "repeat",
    "again",
    "retype",
    "verify",
    "value",
    "header",
    "base64",
];

/// Whose, or which environment: `token_admin`, `password_staging`. Only counts after a name in
/// [`ENDINGS`], because `session_user` is a user name.
const OWNERS: [&str; 24] = [
    "admin",
    "user",
    "customer",
    "client",
    "guest",
    "staff",
    "manager",
    "owner",
    "root",
    "service",
    "system",
    "app",
    "api",
    "web",
    "dev",
    "test",
    "staging",
    "uat",
    "prod",
    "production",
    "live",
    "old",
    "new",
    "current",
];

/// Whether the name sounds like a secret field, such as `access_token` or `user[password]`.
pub(super) fn is_secret(name: &str) -> bool {
    let words = words(name);
    let mut words = words.as_slice();
    while let [rest @ .., last] = words
        && !rest.is_empty()
        && (TAILS.contains(&last.as_str()) || last.chars().all(|c| c.is_ascii_digit()))
    {
        words = rest;
    }
    let Some(last) = words.last() else {
        return false;
    };
    if is_count(words) {
        return false;
    }
    let joined = words.concat();
    let joined = joined.strip_suffix('s').unwrap_or(&joined);
    let last = last.strip_suffix('s').filter(|word| word.len() > 2);
    WORDS.contains(&words[words.len() - 1].as_str())
        || last.is_some_and(|word| WORDS.contains(&word))
        || is_named_so(joined)
        // A run-together name such as `TOKENVALUE` cannot be split into words.
        || TAILS.iter().chain(&OWNERS).any(|tail| joined.strip_suffix(tail).is_some_and(is_named_so))
}

fn is_count(words: &[String]) -> bool {
    let counted = |word: &str| COUNTED.contains(&word);
    match words {
        [.., limit, new, last] if new == "new" && last == "tokens" => counted(limit),
        [.., before, last] if last == "tokens" => counted(before),
        [only] => only.strip_suffix("tokens").is_some_and(counted),
        _ => false,
    }
}

fn is_named_so(joined: &str) -> bool {
    let ends_with = |endings: &[&str]| endings.iter().any(|end| joined.ends_with(end));
    ends_with(&ENDINGS) && !ends_with(&HARMLESS)
}

/// Sometimes a credential, sometimes an error or product code, so the value matters too.
pub(super) fn is_vague(name: &str) -> bool {
    ["key", "code"]
        .iter()
        .any(|vague| name.eq_ignore_ascii_case(vague))
}

/// Like [`is_secret`], plus anything called "key": environment variable and auth parameter names are short.
pub(super) fn is_key(name: &str) -> bool {
    is_secret(name) || words(name).last().is_some_and(|word| word == "key")
}

/// Splits on punctuation and capitals: `X-Api-Key`, `apiKey`, `APIKey2`.
fn words(name: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut before = ' ';
    let mut chars = name.chars().peekable();
    while let Some(c) = chars.next() {
        let starts = c.is_uppercase()
            && (before.is_lowercase()
                || before.is_uppercase() && chars.peek().is_some_and(|next| next.is_lowercase()))
            || c.is_ascii_digit() != before.is_ascii_digit();
        if (starts || !c.is_alphanumeric()) && words.last().is_some_and(|word| !word.is_empty()) {
            words.push(String::new());
        }
        if c.is_alphanumeric()
            && let Some(word) = words.last_mut()
        {
            word.extend(c.to_lowercase());
        }
        before = c;
    }
    words.retain(|word| !word.is_empty());
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_tells_whether_the_field_is_secret() {
        for name in [
            "password",
            "user[password]",
            "client_secret",
            "accessToken",
            "accesstoken",
            "X-Api-Key",
            "pwd",
            "mật khẩu",
            "mat_khau",
            "Authorization",
            "Set-Cookie",
            "Ocp-Apim-Subscription-Key",
            "x-functions-key",
            "DD-APPLICATION-KEY",
            "X-Session-Id",
            "sessionid",
            "device_code",
            "deviceCode",
            "X-JWT",
            "PIN",
            "otp",
            "password_confirmation",
            "passwordConfirm",
            "password2",
            "secretAccessKey",
            "client_assertion",
            "credentials",
            "tokens",
            "pass",
            "sig",
            "Signature",
            "hmac",
            "X-Amz-Signature",
            "APIKey",
            "token_admin",
            "ADMIN_TOKEN_STAGING",
            "TOKENVALUE",
            "PASSWORDCONFIRM",
            "ACCESSKEYID",
            "accessKeyId",
            "PWD",
            "GH_PAT",
            "new_token",
            "admin_tokens",
            "refreshTokens",
        ] {
            assert!(is_secret(name), "{name}");
        }
        for name in [
            "token_type",
            "tokenUrl",
            "secretName",
            "nextPageToken",
            "continuation_token",
            "key",
            "passenger",
            "path",
            "session_user",
            "nextPageTokenValue",
            "tokenCount",
            "max_tokens",
            "maxOutputTokens",
            "max_new_tokens",
            "prompt_tokens",
            "completion_tokens",
            "total_tokens",
            "cache_read_input_tokens",
            "budget_tokens",
            "password_policy",
            "secretary",
            "api_client",
            "passed",
            "bypass",
            "spin",
            "session_state",
            "user",
            "2",
            "",
        ] {
            assert!(!is_secret(name), "{name}");
        }
        assert!(is_key("STRIPE_KEY") && is_key("DB_PASS") && !is_key("KEYCLOAK_URL"));
    }
}
