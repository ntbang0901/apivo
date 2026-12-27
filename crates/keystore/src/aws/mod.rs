//! AWS Secrets Manager và Parameter Store, ký bằng phần ký SigV4 có sẵn.

mod keys;
mod sso;

use std::time::SystemTime;

use base64::{Engine, prelude::BASE64_STANDARD};
use s1post_auth::{SignContext, Signer};
use s1post_core::{Auth, Request, Response};
use serde_json::{Value, json};

use crate::{
    AwsStore as Config, Entry, Keeper, Page, Place, Reach, Sessions, Store, Trouble, TroubleKind,
    keeper::Fetched,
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

/// Khóa để ký một lượt gọi.
#[derive(Clone)]
pub(crate) struct Keys {
    access_key: String,
    secret_key: String,
    session_token: Option<String>,
    /// Vùng ghi trong profile.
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

    /// Vùng trong ARN thắng vùng của kết nối, rồi mới tới vùng của profile.
    fn region(&self, arn: Option<&str>, keys: &Keys) -> Result<String, Trouble> {
        let from_arn = arn.and_then(arn_region);
        let own = Some(self.config.region.trim()).filter(|region| !region.is_empty());
        let region = from_arn
            .or(own)
            .or(keys.region.as_deref())
            .ok_or_else(|| Trouble::other("chưa điền vùng AWS của kết nối"))?;
        let is_name = |letter: char| letter.is_ascii_alphanumeric() || letter == '-';
        // Tên vùng nằm trong tên miền, nên chữ lạ sẽ đưa khóa tới nơi khác.
        if !region.chars().all(is_name) {
            return Err(Trouble::other(format!("vùng AWS viết sai: \"{region}\"")));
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
            .map_err(|error| Trouble::other(format!("không ký được lượt gọi AWS: {error}")))?;
        Ok(ask)
    }

    /// Một lượt gọi kiểu JSON của Secrets Manager hay Parameter Store.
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
            Trouble::other("AWS trả lời không phải JSON. Kiểm tra địa chỉ riêng của kết nối")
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
        let value = value.ok_or_else(|| Trouble::missing("secret này không có giá trị"))?;
        Ok(Fetched::plain(Value::String(value)))
    }

    /// Vì sao AWS từ chối, theo tên lỗi trong câu trả lời.
    fn refused(&self, answer: &Response, region: &str) -> Trouble {
        let text = said(answer).unwrap_or_default();
        let name = error_name(answer);
        match name.as_str() {
            "ResourceNotFoundException" | "ParameterNotFound" | "ParameterVersionNotFound" => {
                Trouble::missing(format!(
                    "không có secret này ở vùng {region}. Kiểm lại vùng và tên"
                ))
            }
            "AccessDeniedException" | "AccessDenied" => Trouble::new(
                TroubleKind::Denied,
                format!(
                    "thiếu quyền secretsmanager:GetSecretValue (hoặc ssm:GetParameter), và kms:Decrypt \
                     nếu dùng khóa riêng: {text}"
                ),
            ),
            "UnrecognizedClientException"
            | "InvalidClientTokenId"
            | "ExpiredTokenException"
            | "ExpiredToken" => {
                // Khóa tạm đã hết: lần sau xin lại.
                self.drop_keys(name.starts_with("Expired"));
                Trouble::new(TroubleKind::Denied, "khóa AWS sai hoặc đã hết hạn")
            }
            "InvalidSignatureException" | "SignatureDoesNotMatch" => Trouble::new(
                TroubleKind::Denied,
                "AWS không nhận chữ ký: secret access key sai, hoặc đồng hồ máy lệch",
            ),
            _ => Trouble::other(format!("AWS trả mã {}: {text}", answer.status)),
        }
    }

    /// `at` trống là các secret của Secrets Manager, `ssm:` là Parameter Store.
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
                    detail: "Chưa đăng nhập".into(),
                });
            }
            Err(trouble) => return Err(trouble),
        };
        let who = self.sts(&keys, &[("Action", "GetCallerIdentity")]).await?;
        let arn = who.get("Arn").map(String::as_str).unwrap_or_default();
        Ok(Reach {
            signed_in: true,
            detail: format!("Liên lạc được, khóa là của {arn}"),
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

/// Tên lỗi, ở câu trả lời JSON hay XML.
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
            Trouble::other("secret này là dữ liệu nhị phân, không đặt vào request dạng chữ được")
        })
}

fn escape(name: &str) -> String {
    name.replace('%', "%25")
        .replace('?', "%3F")
        .replace('#', "%23")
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
