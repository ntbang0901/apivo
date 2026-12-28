//! AWS Secrets Manager and Parameter Store, signed with the existing SigV4 signer.

mod keys;
mod sso;

use std::time::SystemTime;

use base64::{Engine, prelude::BASE64_STANDARD};
use s1post_auth::{SignContext, Signer};
use s1post_core::{Auth, Request, Response};
use serde_json::{Value, json};

use crate::{
    AwsStore as Config, Entry, Keeper, Page, Place, Reach, Sessions, Store, Trouble, TroubleKind,
    cache::Fetched,
    place::escape,
    wire::{Wire, base, request, said},
};

pub(crate) use sso::Pending;

pub(crate) fn is_sso(keeper: &Keeper, profile: &str) -> bool {
    let login = keeper
        .aws
        .as_ref()
        .map(|dir| s1post_auth::load_aws_profile(dir, profile));
    matches!(login, Some(Ok(s1post_auth::AwsLogin::Sso(_))))
}

/// The key that signs one call.
#[derive(Clone)]
pub(crate) struct Keys {
    access_key: String,
    secret_key: String,
    session_token: Option<String>,
    /// Region written in the profile.
    region: Option<String>,
}

pub(crate) struct Aws<'a> {
    keeper: &'a Keeper,
    store: &'a Store,
    config: &'a Config,
    sessions: &'a dyn Sessions,
    wire: Wire<'a>,
}

impl<'a> Aws<'a> {
    pub fn new(
        keeper: &'a Keeper,
        store: &'a Store,
        config: &'a Config,
        sessions: &'a dyn Sessions,
    ) -> Self {
        Self {
            keeper,
            store,
            config,
            sessions,
            wire: keeper.wire(store, sessions),
        }
    }

    /// The region in the ARN beats the connection's region, which beats the profile's.
    fn region(&self, arn: Option<&str>, keys: &Keys) -> Result<String, Trouble> {
        let from_arn = arn.and_then(arn_region);
        let own = Some(self.config.region.trim()).filter(|region| !region.is_empty());
        let region = from_arn
            .or(own)
            .or(keys.region.as_deref())
            .ok_or_else(|| Trouble::other("set the AWS region of this connection"))?;
        let is_name = |letter: char| letter.is_ascii_alphanumeric() || letter == '-';
        // The region name is part of the host name, so odd characters would send the key somewhere
        // else.
        if !region.chars().all(is_name) {
            return Err(Trouble::other(format!("invalid AWS region: \"{region}\"")));
        }
        Ok(region.to_owned())
    }

    fn signed(
        &self,
        service: &str,
        region: &str,
        keys: &Keys,
        headers: &[(&str, &str)],
        body: (&str, String),
    ) -> Result<Request, Trouble> {
        let own = self.config.endpoint.trim();
        let china = if region.starts_with("cn-") { ".cn" } else { "" };
        let address = match own {
            "" => format!("https://{service}.{region}.amazonaws.com{china}"),
            own => own.to_owned(),
        };
        let mut url = base(&address)?;
        if url.path.is_empty() {
            url.path = "/".into();
        }
        let mut ask = request("POST", url, headers, Some(body));
        let mut auth = Auth::new("awsv4")
            .with("accessKey", keys.access_key.as_str())
            .with("secretKey", keys.secret_key.as_str())
            .with("region", region)
            .with("service", service);
        if let Some(token) = &keys.session_token {
            auth = auth.with("sessionToken", token.as_str());
        }
        let context = SignContext {
            now: SystemTime::now(),
            nonce: &|_| String::new(),
        };
        Signer::new(&auth)
            .and_then(|mut signer| signer.sign(&mut ask, &context))
            .map_err(|error| Trouble::other(format!("could not sign the AWS call: {error}")))?;
        Ok(ask)
    }

    /// One JSON-style call to Secrets Manager or Parameter Store.
    async fn json(
        &self,
        service: &str,
        action: &str,
        arn: Option<&str>,
        what: &str,
        body: &Value,
    ) -> Result<Value, Trouble> {
        let keys = self.working().await?;
        let region = self.region(arn, &keys)?;
        let prefix = match service {
            "ssm" => "AmazonSSM",
            own => own,
        };
        let target = format!("{prefix}.{action}");
        let headers = [("X-Amz-Target", target.as_str())];
        let body = ("application/x-amz-json-1.1", body.to_string());
        let ask = self.signed(service, &region, &keys, &headers, body)?;
        let what = format!("{action} {what}");
        let answer = self.wire.send(what.trim_end(), ask, &hidden(&keys)).await?;
        if answer.status >= 300 {
            return Err(self.refused(&answer, &region));
        }
        serde_json::from_slice(&answer.body).map_err(|_| {
            Trouble::other("the AWS response is not JSON. Check the connection's custom endpoint")
        })
    }

    pub async fn read(&self, place: &Place) -> Result<Fetched, Trouble> {
        let path = place.path.as_str();
        let parameter = path.strip_prefix("ssm:");
        let is_arn = path.starts_with("arn:");
        let is_parameter_arn = is_arn && path.split(':').nth(2) == Some("ssm");
        let value = if let Some(name) = parameter.or(is_parameter_arn.then_some(path)) {
            let arn = Some(name).filter(|name| name.starts_with("arn:"));
            let name = match &place.version {
                Some(version) => format!("{name}:{version}"),
                None => name.to_owned(),
            };
            let body = json!({ "Name": name, "WithDecryption": true });
            let answer = self.json("ssm", "GetParameter", arn, &name, &body).await?;
            answer["Parameter"]["Value"].as_str().map(str::to_owned)
        } else {
            let mut body = json!({ "SecretId": path });
            if let Some(version) = &place.version {
                let field = if is_uuid(version) {
                    "VersionId"
                } else {
                    "VersionStage"
                };
                body[field] = json!(version);
            }
            let arn = Some(path).filter(|_| is_arn);
            let answer = self
                .json("secretsmanager", "GetSecretValue", arn, path, &body)
                .await?;
            match answer["SecretString"].as_str() {
                Some(text) => Some(text.to_owned()),
                None => binary(&answer["SecretBinary"])?,
            }
        };
        let value = value.ok_or_else(|| Trouble::missing("this secret has no value"))?;
        Ok(Fetched::plain(Value::String(value)))
    }

    /// Why AWS refused, by the error name in the answer.
    fn refused(&self, answer: &Response, region: &str) -> Trouble {
        let text = said(answer).unwrap_or_default();
        let name = error_name(answer);
        match name.as_str() {
            "ResourceNotFoundException" | "ParameterNotFound" | "ParameterVersionNotFound" => {
                Trouble::missing(format!(
                    "no such secret in region {region}. Check the region and the name"
                ))
            }
            "AccessDeniedException" | "AccessDenied" => Trouble::new(
                TroubleKind::Denied,
                format!(
                    "missing the secretsmanager:GetSecretValue (or ssm:GetParameter) permission, \
                        or kms:Decrypt if it uses a custom key: {text}"
                ),
            ),
            "UnrecognizedClientException"
            | "InvalidClientTokenId"
            | "ExpiredTokenException"
            | "ExpiredToken" => {
                // The temporary key has run out: request a new one next time.
                self.drop_keys(name.starts_with("Expired"));
                Trouble::new(TroubleKind::Denied, "the AWS key is wrong or has expired")
            }
            "InvalidSignatureException" | "SignatureDoesNotMatch" => Trouble::new(
                TroubleKind::Denied,
                "AWS rejected the signature: the secret access key is wrong, or this machine's \
                    clock is off",
            ),
            _ => Trouble::other(format!("AWS returned status {}: {text}", answer.status)),
        }
    }

    /// An empty `at` lists Secrets Manager secrets; `ssm:` is Parameter Store.
    pub async fn browse(
        &self,
        at: &str,
        after: Option<&str>,
        query: &str,
    ) -> Result<Page, Trouble> {
        let query = query.trim();
        let store = at.starts_with("ssm:");
        let mut body = json!({ "MaxResults": if store { 50 } else { 100 } });
        if let Some(after) = after {
            body["NextToken"] = json!(after);
        }
        let (service, action, list) = if store {
            if !query.is_empty() {
                body["ParameterFilters"] =
                    json!([{ "Key": "Name", "Option": "Contains", "Values": [query] }]);
            }
            ("ssm", "DescribeParameters", "Parameters")
        } else {
            if !query.is_empty() {
                body["Filters"] = json!([{ "Key": "name", "Values": [query] }]);
            }
            ("secretsmanager", "ListSecrets", "SecretList")
        };
        let answer = self.json(service, action, None, "", &body).await?;
        let mut entries = vec![];
        if !store && after.is_none() && query.is_empty() {
            entries.push(Entry {
                name: "Parameter Store".into(),
                place: "ssm:".into(),
                folder: true,
            });
        }
        let prefix = if store { "ssm:" } else { "" };
        let found = answer[list].as_array().into_iter().flatten();
        entries.extend(
            found
                .filter_map(|one| one["Name"].as_str())
                .map(|name| Entry {
                    name: name.to_owned(),
                    place: format!("{prefix}{}", escape(name)),
                    folder: false,
                }),
        );
        Ok(Page {
            entries,
            next: answer["NextToken"].as_str().map(str::to_owned),
        })
    }

    pub async fn check(&self) -> Result<Reach, Trouble> {
        let keys = match self.working().await {
            Ok(keys) => keys,
            Err(trouble) if matches!(trouble.kind, TroubleKind::SignIn | TroubleKind::Code) => {
                return Ok(Reach {
                    signed_in: false,
                    detail: "Not signed in".into(),
                });
            }
            Err(trouble) => return Err(trouble),
        };
        let who = self.sts(&keys, &[("Action", "GetCallerIdentity")]).await?;
        let arn = who.get("Arn").map(String::as_str).unwrap_or_default();
        Ok(Reach {
            signed_in: true,
            detail: format!("Connected; the key belongs to {arn}"),
        })
    }
}

fn hidden(keys: &Keys) -> Vec<&str> {
    let token = keys.session_token.as_deref();
    [Some(keys.secret_key.as_str()), token]
        .into_iter()
        .flatten()
        .collect()
}

/// The error name, in a JSON or XML answer.
fn error_name(answer: &Response) -> String {
    let body: Value = serde_json::from_slice(&answer.body).unwrap_or_default();
    match body["__type"].as_str() {
        Some(kind) => kind.rsplit('#').next().unwrap_or(kind).to_owned(),
        None => keys::xml(&answer.body).remove("Code").unwrap_or_default(),
    }
}

fn arn_region(arn: &str) -> Option<&str> {
    arn.split(':').nth(3).filter(|region| !region.is_empty())
}

fn is_uuid(text: &str) -> bool {
    text.len() == 36
        && text.chars().enumerate().all(|(at, letter)| match at {
            8 | 13 | 18 | 23 => letter == '-',
            _ => letter.is_ascii_hexdigit(),
        })
}

fn binary(value: &Value) -> Result<Option<String>, Trouble> {
    let Some(text) = value.as_str() else {
        return Ok(None);
    };
    BASE64_STANDARD
        .decode(text)
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .map(Some)
        .ok_or_else(|| {
            Trouble::other("this secret is binary data and cannot go into a text request")
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_region_and_version_kind() {
        let arn = "arn:aws:secretsmanager:eu-west-1:123:secret:app-AbC";
        assert_eq!(arn_region(arn), Some("eu-west-1"));
        assert!(is_uuid("0a1b2c3d-0000-1111-2222-333344445555"));
        assert!(!is_uuid("AWSPREVIOUS"));
    }
}
