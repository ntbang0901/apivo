//! Resets a password from the server's machine. Works while the server is running: it only opens
//! the data files and does not take the folder lock.

use std::path::Path;

use rusqlite::{OptionalExtension, TransactionBehavior};

use crate::{
    account::{self, login, password},
    audit,
    config::Config,
    data::open,
    door::error::Trouble,
};

pub async fn reset_password(
    data: &Path,
    name: &str,
    new: Option<String>,
) -> Result<String, Trouble> {
    if !super::is_set_up(data)? {
        return Err(Trouble::conflict("the data folder has not been set up yet"));
    }
    let wanted = account::normal_login(name);
    let phc = match new {
        Some(new) => {
            password::check_policy("password", &new, &wanted)?;
            Some(password::hash(new).await?)
        }
        None => None,
    };
    let mut db = open::prepare(data)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let now = s1post_local::now();
    let (account, team): (String, Option<String>) = tx
        .query_row(
            "SELECT id, team FROM account WHERE login = ?1 AND state = 'active'",
            [&wanted],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| Trouble::invalid(format!("there is no account named {wanted}")))?;
    let text = match &phc {
        Some(phc) => {
            login::set_password(&tx, now, &account, phc, None)?;
            format!(
                "Set a new password for {wanted} and signed out every device. API keys still \
                work."
            )
        }
        None => {
            let code = login::issue_reset(&tx, now, &account)?;
            format!(
                "One-time link, valid for one hour:\n{}/reset?code={code}\n\nOr set it directly: \
                    {}",
                Config::load(data)?.address(),
                super::typed(data, &format!("reset-password {wanted} --password-stdin"))
            )
        }
    };
    audit::write(
        &tx,
        now,
        &audit::Entry {
            team: team.as_deref(),
            act: "password.resetByOwner",
            place: &format!("account:{account}"),
            ..audit::Entry::default()
        },
    )?;
    tx.commit()?;
    Ok(text)
}
