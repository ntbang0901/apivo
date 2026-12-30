//! A pipeline trades a service account's key for a token that dies within the hour, so what ends
//! up in build logs and caches is soon worth nothing.

use apivo_access::Caller;
use apivo_wire::ShortToken;
use axum::http::Method;
use rusqlite::params;
use serde_json::{Value, json};

use super::{NewCredential, issue, me::Nothing};
use crate::door::{Call, Endpoint, error::Trouble};

const LIFE: i64 = 60 * 60 * 1000;

pub fn endpoints() -> Vec<Endpoint> {
    vec![Endpoint::session(
        Method::POST,
        "/api/v1/token/short",
        "Trade a service account key for a one-hour token",
        short,
    )]
}

fn not_a_service_key() -> Trouble {
    Trouble::forbidden("only an API key of a service account can be traded for a short token")
}

async fn short(call: Call, _: Caller, _: Nothing) -> Result<ShortToken, Trouble> {
    let ip = call.ip.to_string();
    call.write(move |tx, _, who| {
        let (kind, name, limits, ends, of_service): (String, String, String, Option<i64>, bool) =
            tx.db.query_row(
                "SELECT c.kind, c.name, c.limits, c.expires_at, a.kind = 'service'
                 FROM credential c JOIN account a ON a.id = c.account WHERE c.id = ?1",
                [&who.credential],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )?;
        if kind != "key" || !of_service {
            return Err(not_a_service_key());
        }
        let mut limits: Value = serde_json::from_str(&limits)?;
        limits["from"] = json!(who.credential);
        // A token that could make keys would outlive its hour.
        limits["keys"] = json!(false);
        let until = ends.map_or(tx.now + LIFE, |ends| ends.min(tx.now + LIFE));
        let new = NewCredential {
            account: &who.account,
            kind: "short",
            name: &name,
            client: None,
            limits: &limits.to_string(),
            expires_at: Some(until),
        };
        let issued = issue(tx.db, tx.now, &new)?;
        tx.db.execute(
            "UPDATE credential SET used_at = ?2, used_ip = ?3 WHERE id = ?1",
            params![who.credential, tx.now, ip],
        )?;
        Ok(ShortToken {
            token: issued.token,
            expires_at: until,
        })
    })
    .await
}
