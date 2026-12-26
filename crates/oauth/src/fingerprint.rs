use openssl::sha::sha256;
use serde_json::{Value, json};

use crate::{Config, ExtraParam, Grant};

impl Config {
    /// Hai cấu hình xin ra cùng một token thì có cùng dấu vân tay, nên dùng chung token được.
    ///
    /// Secret và mật khẩu không nằm trong đây: dấu vân tay được cất ở chỗ không mã hóa, và đổi secret
    /// thì token đã cấp vẫn là của client đó.
    pub fn fingerprint(&self) -> String {
        let extra = |list: &[ExtraParam]| -> Value {
            list.iter().map(|p| json!([p.name, p.value])).collect()
        };
        let signs_in = matches!(
            self.grant,
            Grant::AuthorizationCode | Grant::AuthorizationCodePkce | Grant::Implicit
        );
        fingerprint(&json!([
            self.grant.name(),
            self.auth_url.as_ref().filter(|_| signs_in),
            self.token_url,
            self.device_url
                .as_ref()
                .filter(|_| self.grant == Grant::DeviceCode),
            self.client_id,
            self.username
                .as_ref()
                .filter(|_| self.grant == Grant::Password),
            self.scope,
            self.audience,
            self.resource,
            extra(&self.auth_params),
            extra(&self.token_params),
        ]))
    }
}

/// Dấu vân tay của một cách lấy token bất kỳ.
pub fn fingerprint(parts: &Value) -> String {
    let hash = sha256(parts.to_string().as_bytes());
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::request::tests::config;

    #[test]
    fn follows_what_decides_the_token() {
        let base = json!({
            "grant_type": "client_credentials", "accessTokenUrl": "https://a.vn/t", "clientId": "a",
            "clientSecret": "1", "scope": "x",
        });
        let with = |name: &str, value: &str| {
            let mut params = base.clone();
            params[name] = value.into();
            config(params).fingerprint()
        };
        let same = config(base.clone()).fingerprint();
        for (name, value) in [
            ("clientSecret", "2"),
            ("headerPrefix", "Token"),
            ("tokenName", "Tên"),
            ("username", "an"),
        ] {
            assert_eq!(with(name, value), same, "{name}");
        }
        for (name, value) in [
            ("scope", "y"),
            ("clientId", "b"),
            ("accessTokenUrl", "https://b.vn/t"),
            ("audience", "z"),
        ] {
            assert_ne!(with(name, value), same, "{name}");
        }
    }
}
