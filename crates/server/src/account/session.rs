//! Phiên đăng nhập: liệt kê, đăng xuất, xác nhận lại và đổi mật khẩu.

use std::{net::IpAddr, sync::Arc};

use axum::http::Method;
use rusqlite::params;
use s1post_access::Caller;
use s1post_wire::{ClientKind, SessionInfo};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{
    Badge,
    login::{self, Done, SHORT_SESSION},
    me::Nothing,
    password, revoke_all,
};
use crate::{
    app::App,
    audit,
    clock::DAY,
    data::Tx,
    door::{Call, Endpoint, error::Trouble},
};

/// Giờ dùng và hạn chỉ ghi lại khi cách lần trước chừng này, kẻo mỗi lần đọc thành một lần ghi.
const STALE: i64 = 5 * 60 * 1000;

/// Ghi lần dùng khóa, và đẩy hạn của phiên giữ đăng nhập ra xa.
pub async fn touch(app: &Arc<App>, credential: &str, badge: &Badge, ip: IpAddr) {
    let now = app.clock.now();
    if badge.used_at.is_some_and(|at| now - at < STALE) {
        return;
    }
    // Phiên giữ đăng nhập là phiên có hạn ban đầu dài hơn phiên ngắn.
    let stays = badge.kind == "session"
        && badge
            .expires_at
            .is_some_and(|until| until - badge.created_at > SHORT_SESSION);
    let session = app.config.session;
    // Chỉ phiên giữ đăng nhập được đẩy hạn. Khóa khác giữ nguyên hạn trong kho: hạn trong `badge` đọc từ
    // trước, ghi lại là hồi sinh một token vừa bị xoay.
    let expires = stays
        .then(|| (now + session.idle_days * DAY).min(badge.created_at + session.max_days * DAY));
    let (credential, ip) = (credential.to_owned(), ip.to_string());
    let written = app
        .store
        .writer
        .run(move |tx| {
            tx.db.execute(
                "UPDATE credential SET used_at = ?2, used_ip = ?3, expires_at = coalesce(?4, expires_at)
                 WHERE id = ?1 AND revoked_at IS NULL",
                params![credential, tx.now, ip, expires],
            )?;
            Ok(())
        })
        .await;
    // Luồng ghi đang đầy thì lần sau ghi: lượt gọi này không hỏng vì thế.
    if let Err(error) = written {
        app.log.error(now, None, &error.to_string());
    }
}

#[derive(Serialize, JsonSchema)]
pub struct Revoked {
    pub revoked: usize,
}

#[derive(Deserialize, JsonSchema)]
pub struct Confirm {
    password: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct Change {
    old: String,
    new: String,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Changed {
    pub revoked_sessions: usize,
    /// Khóa API không bị thu khi đổi mật khẩu.
    pub kept_keys: i64,
    pub message: String,
}

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        Endpoint::session(
            Method::GET,
            "/api/v1/sessions",
            "Các phiên đang đăng nhập",
            list,
        ),
        Endpoint::session(
            Method::DELETE,
            "/api/v1/sessions/{id}",
            "Đăng xuất một máy",
            revoke_one,
        ),
        Endpoint::session(
            Method::POST,
            "/api/v1/sessions/revoke-others",
            "Đăng xuất mọi máy khác",
            revoke_others,
        ),
        Endpoint::session(Method::POST, "/api/v1/logout", "Đăng xuất", logout),
        Endpoint::session(
            Method::POST,
            "/api/v1/me/confirm",
            "Nhập lại mật khẩu trước việc nặng",
            confirm,
        ),
        Endpoint::session(
            Method::POST,
            "/api/v1/me/password",
            "Đổi mật khẩu",
            change_password,
        ),
    ]
}

async fn list(call: Call, _: Caller, _: Nothing) -> Result<Vec<SessionInfo>, Trouble> {
    call.session_only()?;
    call.read(|db, access, who| {
        let rows = db
            .prepare(
                "SELECT id, client, name, created_at, used_at, used_ip, expires_at FROM credential
                 WHERE account = ?1 AND kind = 'session' AND revoked_at IS NULL
                   AND (expires_at IS NULL OR expires_at > ?2)
                 ORDER BY created_at DESC, id",
            )?
            .query_map(params![who.account, access.now], |r| {
                let id: String = r.get(0)?;
                let client = match r.get::<_, Option<String>>(1)?.as_deref() {
                    Some("cli") => ClientKind::Cli,
                    Some("web") => ClientKind::Web,
                    _ => ClientKind::App,
                };
                Ok(SessionInfo {
                    current: id == who.credential,
                    id,
                    client,
                    name: r.get(2)?,
                    created_at: r.get(3)?,
                    used_at: r.get(4)?,
                    used_ip: r.get(5)?,
                    expires_at: r.get(6)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    })
    .await
}

fn note(
    tx: &Tx,
    who: &Caller,
    ip: &str,
    act: &str,
    detail: serde_json::Value,
) -> Result<(), Trouble> {
    let team = super::team_of(tx.db, &who.account)?;
    audit::write(
        tx.db,
        tx.now,
        &audit::Entry {
            team: team.as_deref(),
            actor: Some(&who.account),
            credential: Some(&who.credential),
            ip: Some(ip),
            act,
            place: &format!("account:{}", who.account),
            detail,
            ..audit::Entry::default()
        },
    )
}

async fn revoke_one(call: Call, _: Caller, _: Nothing) -> Result<Done, Trouble> {
    call.session_only()?;
    let (id, ip) = (call.spot.item.clone(), call.ip.to_string());
    call.write(move |tx, _, who| {
        let name: String = tx
            .db
            .prepare(
                "UPDATE credential SET revoked_at = ?3
                 WHERE id = ?1 AND account = ?2 AND kind = 'session' AND revoked_at IS NULL
                 RETURNING name",
            )?
            .query_map(params![id, who.account, tx.now], |r| r.get(0))?
            .next()
            .ok_or_else(Trouble::not_found)??;
        tx.changed(|c| {
            c.credentials.insert(id);
        });
        note(tx, who, &ip, "session.revoke", json!({ "name": name }))?;
        Ok(Done {})
    })
    .await
}

async fn revoke_others(call: Call, _: Caller, _: Nothing) -> Result<Revoked, Trouble> {
    call.session_only()?;
    let ip = call.ip.to_string();
    call.write(move |tx, _, who| {
        let kinds = ["session", "short"];
        let ids = revoke_all(tx.db, tx.now, &who.account, &kinds, Some(&who.credential))?;
        let revoked = ids.len();
        tx.changed(|c| c.credentials.extend(ids));
        note(
            tx,
            who,
            &ip,
            "session.revokeOthers",
            json!({ "count": revoked }),
        )?;
        Ok(Revoked { revoked })
    })
    .await
}

async fn logout(call: Call, _: Caller, _: Nothing) -> Result<Done, Trouble> {
    call.session_only()?;
    call.write(|tx, _, who| {
        tx.db.execute(
            "UPDATE credential SET revoked_at = ?2 WHERE id = ?1",
            params![who.credential, tx.now],
        )?;
        let id = who.credential.clone();
        tx.changed(|c| {
            c.credentials.insert(id);
        });
        Ok(Done {})
    })
    .await
}

/// Kiểm mật khẩu của người đang đăng nhập, có đếm lần sai: phiên bị lấy mất không được dò thoải mái.
async fn check_own(call: &Call, field: &str, password: String) -> Result<String, Trouble> {
    let app = &call.app;
    let (login, phc): (String, String) = call
        .read(|db, _, who| {
            Ok(db.query_row(
                "SELECT a.login, p.phc FROM account a JOIN password p ON p.account = a.id
                 WHERE a.id = ?1",
                [&who.account],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?)
        })
        .await?;
    app.attempts
        .start(&login, call.ip, app.clock.now())
        .map_err(Trouble::too_many)?;
    if password::verify(password, Some(phc)).await? == password::Checked::Wrong {
        app.attempts.failed(&login, call.ip, app.clock.now());
        return Err(Trouble::invalid_field(field, "mật khẩu không đúng"));
    }
    app.attempts.succeeded(&login, call.ip);
    Ok(login)
}

async fn confirm(call: Call, _: Caller, asked: Confirm) -> Result<Done, Trouble> {
    call.session_only()?;
    check_own(&call, "password", asked.password).await?;
    call.write(|tx, _, who| {
        tx.db.execute(
            "UPDATE credential SET fresh_at = ?2 WHERE id = ?1",
            params![who.credential, tx.now],
        )?;
        Ok(Done {})
    })
    .await
}

async fn change_password(call: Call, _: Caller, asked: Change) -> Result<Changed, Trouble> {
    call.session_only()?;
    let login = check_own(&call, "old", asked.old).await?;
    password::check_policy("new", &asked.new, &login)?;
    let phc = password::hash(asked.new).await?;
    let ip = call.ip.to_string();
    call.write(move |tx, _, who| {
        let ids = login::set_password(tx.db, tx.now, &who.account, &phc, Some(&who.credential))?;
        let revoked_sessions = ids.len();
        tx.changed(|c| c.credentials.extend(ids));
        let kept_keys: i64 = tx.db.query_row(
            "SELECT count(*) FROM credential WHERE account = ?1 AND kind = 'key'
               AND revoked_at IS NULL AND (expires_at IS NULL OR expires_at > ?2)",
            params![who.account, tx.now],
            |r| r.get(0),
        )?;
        note(tx, who, &ip, "password.change", json!({}))?;
        let message = match kept_keys {
            0 => "đã đổi mật khẩu và đăng xuất các máy khác".to_owned(),
            _ => format!(
                "đã đổi mật khẩu và đăng xuất các máy khác; {kept_keys} khóa API vẫn dùng được, thu ở phần khóa nếu cần"
            ),
        };
        Ok(Changed {
            revoked_sessions,
            kept_keys,
            message,
        })
    })
    .await
}
