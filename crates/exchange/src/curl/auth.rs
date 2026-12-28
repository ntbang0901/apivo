use base64::{Engine, engine::general_purpose::STANDARD};
use s1post_store::{AuthDoc, Field};
use serde_json::Value;

const AUTHORIZATION: &str = "authorization";

/// Sign-in flags.
#[derive(Default)]
pub(super) struct Login {
    user: Option<String>,
    bearer: Option<String>,
    /// `provider:provider:region:service`.
    sigv4: Option<String>,
    digest: bool,
    ntlm: bool,
}

impl Login {
    pub fn take(&mut self, flag: &str, value: &str) {
        match flag {
            "user" => self.user = Some(value.to_owned()),
            "oauth2-bearer" => self.bearer = Some(value.to_owned()),
            "aws-sigv4" => self.sigv4 = Some(value.to_owned()),
            "digest" => self.digest = true,
            "ntlm" => self.ntlm = true,
            other => unreachable!("flag --{other} is not handled"),
        }
    }

    /// A hand-written `Authorization` header beats every flag, as in curl. `in_url` is the name and password written in the
    /// address.
    pub fn auth(
        &self,
        headers: &mut Vec<Field>,
        in_url: Option<(String, String)>,
        host: &str,
        notes: &mut Vec<String>,
    ) -> Option<AuthDoc> {
        let is_auth = |field: &Field| field.name.eq_ignore_ascii_case(AUTHORIZATION);
        let mut typed = headers.iter().filter(|field| is_auth(field));
        if let Some(first) = typed.next() {
            let auth = from_header(first.value.as_deref().unwrap_or_default())
                .filter(|_| typed.next().is_none());
            if auth.is_some() {
                headers.retain(|field| !is_auth(field));
            }
            return auth;
        }
        if let Some(token) = &self.bearer {
            return Some(doc("bearer", &[("token", token)]));
        }
        let (user, password) = match &self.user {
            None => in_url?,
            Some(user) => match user.split_once(':') {
                Some((user, password)) => (user.to_owned(), password.to_owned()),
                None => {
                    // Do not repeat the name, since some put the secret key itself there.
                    notes.push(
                        "the command has no password; enter it in the Authorization settings"
                            .into(),
                    );
                    (user.clone(), String::new())
                }
            },
        };
        if let Some(scope) = &self.sigv4 {
            return Some(aws(scope, host, &user, &password, notes));
        }
        if self.ntlm {
            let (domain, user) = user.split_once(['\\', '/']).unwrap_or(("", &user));
            let mut params = vec![("username", user), ("password", &password)];
            if !domain.is_empty() {
                params.push(("domain", domain));
            }
            return Some(doc("ntlm", &params));
        }
        let kind = if self.digest { "digest" } else { "basic" };
        Some(doc(kind, &[("username", &user), ("password", &password)]))
    }
}

fn doc(kind: &str, params: &[(&str, &str)]) -> AuthDoc {
    AuthDoc {
        kind: kind.to_owned(),
        params: params
            .iter()
            .map(|(name, value)| ((*name).to_owned(), Value::from(*value)))
            .collect(),
    }
}

/// `None` when the header is not a type the app has fields for, in which case the header is kept as is.
fn from_header(value: &str) -> Option<AuthDoc> {
    let (scheme, rest) = value.split_once(' ')?;
    let rest = rest.trim();
    if scheme.eq_ignore_ascii_case("bearer") && !rest.is_empty() {
        return Some(doc("bearer", &[("token", rest)]));
    }
    if !scheme.eq_ignore_ascii_case("basic") {
        return None;
    }
    let pair = String::from_utf8(STANDARD.decode(rest).ok()?).ok()?;
    let (user, password) = pair.split_once(':')?;
    Some(doc("basic", &[("username", user), ("password", password)]))
}

/// Without a region or service curl takes them from the host name: `service.region.amazonaws.com`.
fn aws(scope: &str, host: &str, user: &str, password: &str, notes: &mut Vec<String>) -> AuthDoc {
    let mut scope = scope.split(':');
    let providers = [scope.next(), scope.next()];
    if providers[0].is_some_and(|name| !name.eq_ignore_ascii_case("aws")) {
        notes.push("the app only signs the AWS way, not for other providers".into());
    }
    let mut labels = host.split('.');
    let (service, region) = (labels.next(), labels.next());
    let filled = |given: Option<&'_ str>, guess: Option<&'_ str>| {
        let given = given.filter(|text| !text.is_empty());
        given.or(guess).unwrap_or_default().to_owned()
    };
    let region = filled(scope.next(), region);
    let service = filled(scope.next(), service);
    let params = [
        ("accessKey", user),
        ("secretKey", password),
        ("region", &region),
        ("service", &service),
    ];
    doc("awsv4", &params)
}
