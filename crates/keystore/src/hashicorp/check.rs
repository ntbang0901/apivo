//! Testing a connection.

use serde_json::Value;

use super::Vault;
use crate::{Trouble, TroubleKind};

impl Vault<'_> {
    /// Whether the store answers, and whether the sign-in works.
    pub async fn check(&self) -> Result<crate::Reach, Trouble> {
        let health = [("standbyok", "true"), ("perfstandbyok", "true")];
        let answer = self
            .call("GET", "sys/health", &health, None, None, &[])
            .await?;
        match answer.status {
            200 | 429 | 472 | 473 => {}
            501 => return Err(Trouble::other("this Vault is not initialized yet")),
            503 => {
                return Err(Trouble::new(
                    TroubleKind::Unreachable,
                    "Vault is sealed or in maintenance",
                ));
            }
            status => {
                return Err(Trouble::other(format!(
                    "this address returned status {status}, so it does not look like Vault"
                )));
            }
        }
        // A typed token that fails is an error, not "not signed in": elsewhere the key still looks
        // complete and would show as ready.
        match self.authed("GET", "auth/token/lookup-self", &[]).await {
            Ok(answer) if answer.status == 200 => {
                let body: Value = serde_json::from_slice(&answer.body).unwrap_or_default();
                let name = body["data"]["display_name"].as_str().unwrap_or_default();
                let detail = match name {
                    "" => "Connected and signed in".to_owned(),
                    name => format!("Connected, signed in as {name}"),
                };
                Ok(crate::Reach {
                    signed_in: true,
                    detail,
                })
            }
            Ok(answer) => Err(Trouble::other(format!(
                "connected, but Vault returned status {} when asked about the session",
                answer.status
            ))),
            Err(trouble)
                if trouble.kind == TroubleKind::SignIn
                    && !matches!(self.static_token(), Some(Ok(_))) =>
            {
                Ok(crate::Reach {
                    signed_in: false,
                    detail: "Connected, not signed in".into(),
                })
            }
            Err(trouble) => Err(trouble),
        }
    }
}
