//! PKCE (RFC 7636): proves that whoever exchanges the code is whoever opened the sign-in page.

use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use openssl::sha::sha256;

use serde::{Deserialize, Serialize};

use crate::{OAuthError, random_text};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Challenge {
    #[default]
    S256,
    Plain,
}

impl Challenge {
    pub fn name(self) -> &'static str {
        match self {
            Self::S256 => "S256",
            Self::Plain => "plain",
        }
    }
}

#[derive(Clone)]
pub struct Pkce {
    pub verifier: String,
    pub method: Challenge,
}

impl Pkce {
    /// `own` is the verifier the user set; when empty a new one is generated.
    pub fn new(method: Challenge, own: Option<&str>) -> Result<Self, OAuthError> {
        let verifier = match own {
            Some(own) => own.to_owned(),
            None => random_text(64)?,
        };
        let allowed = |c: char| c.is_ascii_alphanumeric() || "-._~".contains(c);
        if !(43..=128).contains(&verifier.len()) || !verifier.chars().all(allowed) {
            return Err(OAuthError::Invalid(
                "the code verifier must be 43 to 128 characters, only unaccented letters, digits and - . _ ~"
                    .into(),
            ));
        }
        Ok(Self { verifier, method })
    }

    pub fn challenge(&self) -> String {
        match self.method {
            Challenge::S256 => BASE64_URL_SAFE_NO_PAD.encode(sha256(self.verifier.as_bytes())),
            Challenge::Plain => self.verifier.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_example_of_the_standard() {
        let own = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let pkce = Pkce::new(Challenge::S256, Some(own)).unwrap();
        assert_eq!(
            pkce.challenge(),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
        let plain = Pkce::new(Challenge::Plain, Some(own)).unwrap();
        assert_eq!(plain.challenge(), own);
    }

    #[test]
    fn a_verifier_the_server_would_refuse_is_caught_early() {
        for bad in ["ngan", &"a".repeat(129), &"ă".repeat(50), &"a b".repeat(20)] {
            assert!(Pkce::new(Challenge::S256, Some(bad)).is_err(), "{bad}");
        }
    }

    #[test]
    fn every_login_gets_its_own_verifier() {
        let new = || Pkce::new(Challenge::S256, None).unwrap().verifier;
        assert_ne!(new(), new());
        assert_eq!(new().len(), 64);
    }
}
