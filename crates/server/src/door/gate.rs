//! Asks for the key at the door, before the body is read: a stranger cannot make the server read 8
//! MB.

use s1post_access::{Access, Act, Caller, Limits, Need, On, Pass, allowed};
use s1post_wire::ErrorCode;
use serde_json::json;

use super::{
    Call, Spot, Target,
    error::{ApiError, Trouble},
};
use crate::account;

pub(super) async fn gate<N: Need>(call: &Call) -> Result<Pass<N>, Trouble> {
    let spot = call.spot.clone();
    let refused = call
        .read(move |_, access, who| match spot.pass::<N>(access, who) {
            Err(Trouble::Api(error)) => {
                let error = match error.code {
                    ErrorCode::Forbidden => explain(access, who, &spot, N::ACT, error)?,
                    _ => error,
                };
                let team = account::team_of(access.db, &who.account)?;
                Ok(Err((who.account.clone(), team, Trouble::Api(error))))
            }
            other => other.map(Ok),
        })
        .await?;
    refused.map_err(|(account, team, trouble)| {
        call.app.denied(call, &account, team);
        trouble
    })
}

/// Visible but not allowed: say whether the key is limited, or who can grant the right.
fn explain(
    access: &Access,
    who: &Caller,
    spot: &Spot,
    act: Act,
    mut error: ApiError,
) -> Result<ApiError, Trouble> {
    let team = match &spot.team {
        Some(team) => Some(team.clone()),
        None => account::team_of(access.db, &who.account)?,
    };
    let team = team
        .filter(|_| spot.target == Target::Team)
        .unwrap_or_default();
    let on = match spot.target {
        Target::Server => On::Server,
        Target::Team => On::Team(&team),
        Target::Item => On::Item(&spot.workspace, &spot.item),
        Target::Workspace | Target::Removed | Target::Inside => On::Workspace(&spot.workspace),
    };
    if who.limits != Limits::default() {
        let mut unlimited = who.clone();
        unlimited.limits = Limits::default();
        let without_limits = access
            .path(on)?
            .is_some_and(|path| allowed(&unlimited, &path).has(act));
        if without_limits {
            let message = "this key is limited and cannot do this";
            return Ok(ApiError::new(error.code, message));
        }
    }
    let names = account::who_can_grant(access, &spot.workspace, &team, who)?;
    error.detail = Some(json!({ "askTo": names }));
    Ok(error)
}
