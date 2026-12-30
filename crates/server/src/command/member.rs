//! `apivo-server member …`: accounts for the rest of the team. Like `reset-password` it opens the
//! data files directly, so it works while the server is running and the server sees it at once.

use std::path::Path;

use clap::{Subcommand, ValueEnum};
use rusqlite::{Connection, TransactionBehavior};

use super::args::HELP;
use crate::{
    account::member::{self, By, Found, Role},
    clock::{self, DAY},
    config::Config,
    data::open,
    door::error::Trouble,
    invite::Invite,
};

#[derive(Subcommand)]
pub enum MemberCommand {
    /// Create an account and print the message to send to that person
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "apivo-server member add <NAME> [OPTIONS]")]
    Add {
        /// Login name
        #[arg(value_name = "NAME", help_heading = "Arguments")]
        login: String,
        /// Full name, shown next to their changes
        #[arg(long, value_name = "TEXT")]
        name: Option<String>,
        /// developer (default), admin or team-manager
        #[arg(
            long,
            value_name = "ROLE",
            default_value = "developer",
            hide_default_value = true,
            hide_possible_values = true
        )]
        role: Role,
    },
    /// List everyone with an account
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "apivo-server member list")]
    List,
    /// Give someone another role
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "apivo-server member role <NAME> <ROLE>")]
    Role {
        /// Login name
        #[arg(value_name = "NAME", help_heading = "Arguments")]
        login: String,
        /// developer, admin or team-manager
        #[arg(
            value_name = "ROLE",
            help_heading = "Arguments",
            hide_possible_values = true
        )]
        role: Role,
    },
    /// Turn an account off: signs out every device and revokes its keys at once
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "apivo-server member off <NAME>")]
    Off {
        /// Login name
        #[arg(value_name = "NAME", help_heading = "Arguments")]
        login: String,
    },
    /// Let an account that was turned off sign in again
    #[command(help_template = HELP, next_help_heading = "Options", override_usage = "apivo-server member on <NAME>")]
    On {
        /// Login name
        #[arg(value_name = "NAME", help_heading = "Arguments")]
        login: String,
    },
}

impl ValueEnum for Role {
    fn value_variants<'a>() -> &'a [Self] {
        &Self::ALL
    }

    fn to_possible_value(&self) -> Option<clap::builder::PossibleValue> {
        Some(clap::builder::PossibleValue::new(self.typed()))
    }
}

/// Runs `work` in one write transaction on the store of a server that has been set up.
pub(super) fn with_store<T>(
    data: &Path,
    work: impl FnOnce(&Connection, i64) -> Result<T, Trouble>,
) -> Result<T, Trouble> {
    if !super::is_set_up(data)? {
        return Err(Trouble::conflict(&format!(
            "{} has not been set up yet; run {} first",
            data.display(),
            super::typed_once(data, "setup")
        )));
    }
    let mut db = open::prepare(data)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let done = work(&tx, apivo_local::now())?;
    tx.commit()?;
    Ok(done)
}

/// What the person needs, ready to be copied to them. The code is printed here and nowhere else.
pub(super) fn message(data: &Path, login: &str, code: &str, life: i64) -> Result<String, Trouble> {
    let invite = Invite::of(data, &Config::load(data)?)?;
    let valid = match life / DAY {
        0 => "1 hour".to_owned(),
        days => format!("{days} days"),
    };
    Ok(format!(
        "Send this to {login}, privately. The code is shown only now.\n\
         \n\
         \x20 Open apivo and paste this invite link:\n\
         \x20   {}\n\
         \x20 Username: {login}\n\
         \x20 One-time code, typed as the password (works once, for {valid}):\n\
         \x20   {code}\n\
         \n\
         apivo then asks you to choose your own password.",
        invite.link
    ))
}

pub fn member(data: &Path, command: MemberCommand) -> Result<String, Trouble> {
    match command {
        MemberCommand::Add { login, name, role } => {
            // The message is made before anything is kept: without it the code would be lost.
            with_store(data, |db, now| {
                if matches!(member::find(db, &login), Ok(found) if !found.active) {
                    return Err(Trouble::conflict(&format!(
                        "{login} is turned off; turn it back on with member on"
                    )));
                }
                member::add(db, now, By::default(), &login, name.as_deref(), role)?;
                let found = member::find(db, &login)?;
                let (code, life) = member::code(db, now, &found)?;
                Ok(format!(
                    "Added {} as {}.\n\n{}",
                    found.login,
                    role.typed(),
                    message(data, &found.login, &code, life)?
                ))
            })
        }
        MemberCommand::List => with_store(data, |db, now| Ok(table(&member::list(db, now)?))),
        MemberCommand::Role { login, role } => {
            let Found { login, .. } = with_store(data, |db, now| {
                member::set_role(db, now, By::default(), &login, role)
            })?;
            Ok(format!("{login} is now {}.", role.typed()))
        }
        MemberCommand::Off { login } => {
            let (found, _) = with_store(data, |db, now| {
                member::turn_off(db, now, By::default(), &login)
            })?;
            Ok(match found.active {
                true => format!(
                    "Turned {} off: every device is signed out and every key is revoked.",
                    found.login
                ),
                false => format!("{} was already off.", found.login),
            })
        }
        MemberCommand::On { login } => {
            let found = with_store(data, |db, now| {
                member::turn_on(db, now, By::default(), &login)
            })?;
            if found.active {
                return Ok(format!("{} was not off.", found.login));
            }
            let next = match found.joined {
                true => "They sign in with their password as before.".to_owned(),
                false => format!(
                    "They have not chosen a password yet; get a new one-time code with: {}",
                    super::typed(
                        data,
                        &format!("reset-password {}", super::quoted(&found.login))
                    )
                ),
            };
            Ok(format!("Turned {} back on. {next}", found.login))
        }
    }
}

fn table(members: &[member::Member]) -> String {
    let rows: Vec<[String; 6]> = members
        .iter()
        .map(|one| {
            let role = Role::ALL.into_iter().find(|role| role.stored() == one.role);
            let role = role.map_or_else(|| one.role.clone(), |role| role.typed().to_owned());
            let state = match (one.active, one.joined) {
                (false, _) => "off",
                (true, false) => "invited",
                (true, true) => "active",
            };
            let seen = one.seen.map_or_else(
                || "never".to_owned(),
                |at| format!("{} UTC", clock::utc(at)[..16].replace('T', " ")),
            );
            [
                one.login.clone(),
                role,
                state.to_owned(),
                one.devices.to_string(),
                seen,
                one.name.clone(),
            ]
        })
        .collect();
    let head = ["USERNAME", "ROLE", "STATE", "DEVICES", "LAST SEEN", "NAME"];
    let head = head.map(str::to_owned);
    let mut widths = [0; 6];
    for row in std::iter::once(&head).chain(&rows) {
        for (width, cell) in widths.iter_mut().zip(row) {
            *width = (*width).max(cell.chars().count());
        }
    }
    let lines: Vec<String> = std::iter::once(&head)
        .chain(&rows)
        .map(|row| {
            let cells = row.iter().zip(widths);
            let line: Vec<String> = cells
                .map(|(cell, width)| format!("{cell:<width$}"))
                .collect();
            line.join("  ").trim_end().to_owned()
        })
        .collect();
    lines.join("\n")
}
