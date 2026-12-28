use base64::{
    Engine,
    alphabet::URL_SAFE,
    engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig, general_purpose::NO_PAD},
};
use serde_json::{Map, Value};

/// The readable part of a JWT. The signature is not checked.
#[derive(Clone, Debug, PartialEq)]
pub struct Jwt {
    pub header: Map<String, Value>,
    pub claims: Map<String, Value>,
}

impl Jwt {
    /// `None` when the string is not a JWT, for instance an opaque token.
    pub fn decode(token: &str) -> Option<Self> {
        let mut parts = token.trim().split('.');
        let (header, claims) = (parts.next()?, parts.next()?);
        parts.next()?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            header: object(header)?,
            claims: object(claims)?,
        })
    }

    /// Milliseconds since 1970.
    pub fn expires_at(&self) -> Option<i64> {
        self.claims
            .get("exp")
            .and_then(seconds)
            .map(|at| at.saturating_mul(1000))
    }

    /// Whose token this is, in a form the user recognises.
    pub fn account(&self) -> Option<&str> {
        [
            "email",
            "preferred_username",
            "upn",
            "username",
            "name",
            "sub",
            "client_id",
        ]
        .into_iter()
        .find_map(|name| self.claims.get(name)?.as_str())
        .filter(|text| !text.is_empty())
    }
}

/// A number of seconds, also when the server writes it as a string or a decimal.
pub(crate) fn seconds(value: &Value) -> Option<i64> {
    let number = match value {
        Value::Number(number) => number.as_f64()?,
        Value::String(text) => text.trim().parse().ok()?,
        _ => return None,
    };
    number.is_finite().then_some(number as i64)
}

fn object(part: &str) -> Option<Map<String, Value>> {
    let lenient = NO_PAD.with_decode_padding_mode(DecodePaddingMode::Indifferent);
    let lenient: GeneralPurposeConfig = lenient;
    let bytes = GeneralPurpose::new(&URL_SAFE, lenient).decode(part).ok()?;
    match serde_json::from_slice(&bytes).ok()? {
        Value::Object(map) => Some(map),
        _ => None,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use base64::prelude::BASE64_URL_SAFE_NO_PAD;
    use serde_json::json;

    use super::*;

    pub fn jwt(claims: Value) -> String {
        let part = |value: Value| BASE64_URL_SAFE_NO_PAD.encode(value.to_string());
        format!("{}.{}.chu-ky", part(json!({ "alg": "none" })), part(claims))
    }

    #[test]
    fn reads_claims_and_expiry() {
        let token = jwt(json!({ "sub": "1", "email": "bình@vi.vn", "exp": 1_900_000_000 }));
        let found = Jwt::decode(&token).unwrap();
        assert_eq!(found.account(), Some("bình@vi.vn"));
        assert_eq!(found.expires_at(), Some(1_900_000_000_000));
        let odd = Jwt::decode(&jwt(json!({ "exp": "12.9" }))).unwrap();
        assert_eq!(odd.expires_at(), Some(12_000));
        assert_eq!(odd.account(), None);
    }

    #[test]
    fn other_tokens_are_not_jwts() {
        for text in ["", "abc", "a.b.c", "a.b", "e30.e30.x.y", "W10.W10.x"] {
            assert!(Jwt::decode(text).is_none(), "{text}");
        }
    }
}
