//! `apivo env` and `apivo globals`: environment variables and globals.

use std::io::{self, IsTerminal};

use anyhow::{Result, anyhow, bail};
use apivo_core::value_to_text;
use apivo_exchange::looks_secret;
use apivo_shared::values::secret_owner;
use apivo_store::{Doc, EnvironmentDoc, GLOBALS, Kind, Place, VariableDoc};
use serde_json::json;

use super::{find, guard, out::Out, space::Space, trash};
use crate::{
    args::{EnvCommand, GlobalsCommand, SetArgs},
    ask::{Answer, hidden},
    fail::{Code, Fail},
};

mod show;

use show::{get, list, seen};

pub async fn env(command: EnvCommand, space: &mut Space, out: &Out) -> Result<u8> {
    match command {
        EnvCommand::List { filter } => list(space, out, filter.as_deref())?,
        EnvCommand::Get { env, name } => {
            let id = environment(space, &env)?;
            get(space, out, &id, name.as_deref())?;
        }
        EnvCommand::Create {
            name,
            values,
            extends,
            description,
            env_color,
            careful,
            confirm_changes,
            plain,
            force,
        } => {
            let extends = match extends {
                Some(key) => Some(environment(space, &key)?),
                None => None,
            };
            let mut doc = EnvironmentDoc {
                name: find::normal(&name),
                description: description.unwrap_or_default(),
                color: env_color.unwrap_or_default(),
                careful: careful || confirm_changes,
                confirm_changes,
                extends,
                ..EnvironmentDoc::default()
            };
            create(space, out, &mut doc, &values, plain, force)?;
        }
        EnvCommand::Set { env, change } => {
            let id = environment(space, &env)?;
            set(space, out, &id, change).await?;
        }
        EnvCommand::Unset { env, names } => {
            let id = environment(space, &env)?;
            unset(space, out, &id, &names)?;
        }
        EnvCommand::Delete { env } => {
            let id = environment(space, &env)?;
            let entry = space.files.get(&id)?;
            let view = find::view(&space.files, entry);
            let name = entry.doc.name().to_owned();
            out.confirm(&format!("Delete environment \"{name}\"?"))
                .await?;
            let place = trash::throw(space, &[id])?;
            out.emit(&json!({"deleted": view}), || {
                format!("Deleted environment \"{name}\". {place}")
            })?;
        }
    }
    Ok(0)
}

pub async fn globals(command: GlobalsCommand, space: &mut Space, out: &Out) -> Result<u8> {
    match command {
        GlobalsCommand::Get { name } => get(space, out, GLOBALS, name.as_deref())?,
        GlobalsCommand::Set { change } => set(space, out, GLOBALS, change).await?,
        GlobalsCommand::Unset { names } => unset(space, out, GLOBALS, &names)?,
    }
    Ok(0)
}

pub fn environment(space: &Space, key: &str) -> Result<String> {
    let entry = find::item(&space.files, key, &[Kind::Environment], "environment")?;
    Ok(entry.id.clone())
}

fn read(space: &Space, id: &str) -> Result<(EnvironmentDoc, String)> {
    let entry = space.files.get(id)?;
    if let Some(problem) = &entry.problem {
        let file = find::relative(&space.files, &entry.path);
        bail!("{file}: {}", problem.message);
    }
    match entry.doc.as_ref() {
        Doc::Environment(doc) => Ok((doc.clone(), entry.revision.clone())),
        _ => Err(anyhow!("this is not an environment")),
    }
}

/// `--plain` already says this is not a secret, so no reminder is needed after writing. A blocking
/// workspace still refuses.
fn save(space: &mut Space, id: &str, doc: EnvironmentDoc, revision: &str) -> Result<()> {
    let doc = Doc::Environment(doc);
    guard::check(space, id, &doc)?;
    space.files.save(id, doc, Some(revision))?;
    Ok(())
}

fn pair(text: &str) -> Result<(String, String)> {
    match text.split_once('=') {
        Some((name, value)) if !name.trim().is_empty() => {
            Ok((find::normal(name), value.to_owned()))
        }
        // The typed text is not repeated, because it may be the secret value itself.
        _ => Err(Fail::usage("each variable must be NAME=VALUE").into()),
    }
}

fn is_vault_pointer(value: &str) -> bool {
    VariableDoc::new("", value).vault_item().is_some()
}

/// Workspace files get committed to Git, so what looks like a secret only goes in when told to.
fn check_plain(name: &str, value: &str, plain: bool) -> Result<()> {
    if plain || value.is_empty() || is_vault_pointer(value) || !looks_secret(name, value) {
        return Ok(());
    }
    Err(Fail::refused(format!(
        "{name} looks like a secret, so nothing was written. Set it with apivo env set <ENV> {name} --secret (value passed on stdin), or add --plain if it is not a secret"
    ))
    .into())
}

/// The variable used when several share a name: the last enabled one.
fn current(variables: &[VariableDoc], name: &str) -> Option<usize> {
    let same = variables.iter().enumerate();
    let same = same.filter(|(_, one)| find::normal(&one.name) == name);
    same.max_by_key(|(at, one)| (one.enabled, *at))
        .map(|(at, _)| at)
}

fn create(
    space: &mut Space,
    out: &Out,
    doc: &mut EnvironmentDoc,
    values: &[String],
    plain: bool,
    force: bool,
) -> Result<()> {
    if doc.name.is_empty() {
        bail!("the environment name cannot be empty");
    }
    let wanted = find::folded(&doc.name);
    let taken: Vec<String> = space
        .files
        .environments()
        .iter()
        .filter(|id| {
            let entry = space.files.get(id);
            entry.is_ok_and(|entry| find::folded(entry.doc.name()) == wanted)
        })
        .cloned()
        .collect();
    let replaces = force && taken.len() == 1;
    if !taken.is_empty() && !replaces {
        let message = format!("an environment named \"{}\" already exists", doc.name);
        return Err(Fail::new(Code::Conflict, message).into());
    }
    for text in values {
        let (name, value) = pair(text)?;
        check_plain(&name, &value, plain)?;
        doc.variables.push(VariableDoc::new(name, value));
    }
    let (id, done) = match taken.first() {
        Some(id) => {
            replace(space, id, doc.clone())?;
            (id.clone(), "Replaced")
        }
        None => {
            let place = Place {
                parent: None,
                index: None,
            };
            let doc = Doc::Environment(doc.clone());
            guard::check(space, "", &doc)?;
            (space.files.add(doc, &place)?, "Created")
        }
    };
    let entry = space.files.get(&id)?;
    out.emit(&find::view(&space.files, entry), || {
        let file = find::relative(&space.files, &entry.path);
        format!("{done} environment \"{}\" ({file})", doc.name)
    })
}

/// The new one replaces the old entirely, so local values and secrets this machine holds for the old one
/// are dropped too. Left behind, they would still beat the values just written.
fn replace(space: &mut Space, id: &str, doc: EnvironmentDoc) -> Result<()> {
    let (old, revision) = read(space, id)?;
    let gone: Vec<String> = seen(space, id, &old.variables)?
        .into_iter()
        .map(|one| one.name)
        .collect();
    save(space, id, doc, &revision)?;
    forget(space, id, &gone)
}

fn forget(space: &Space, id: &str, names: &[String]) -> Result<()> {
    if let Some(db) = space.db()? {
        let workspace = space.local_id(db)?;
        for name in names {
            db.remove_secret(&secret_owner(workspace, id), name)?;
            db.forget_local_value(workspace, id, name)?;
        }
    }
    Ok(())
}

/// Secret values are typed in the terminal or passed on stdin, never on the command line.
async fn secret_value(name: &str) -> Result<String> {
    let value = if io::stdin().is_terminal() {
        match hidden(&format!("Value of \"{name}\": ")).await {
            Answer::Typed(value) => value,
            Answer::Cancelled => return Err(Fail::refused("canceled; nothing was done").into()),
            Answer::Nobody => return Err(Fail::usage("pass the value on stdin").into()),
        }
    } else {
        let text = io::read_to_string(io::stdin())?;
        // `echo` and most programs add a newline that is not part of the value.
        let value = text.strip_suffix('\n').unwrap_or(&text);
        value.strip_suffix('\r').unwrap_or(value).to_owned()
    };
    if value.is_empty() {
        let message = "no value given. Pass it on stdin, or run in a terminal";
        return Err(Fail::usage(message).into());
    }
    Ok(value)
}

async fn set(space: &mut Space, out: &Out, id: &str, change: SetArgs) -> Result<()> {
    let (mut doc, revision) = read(space, id)?;
    let before = doc.clone();
    let mut wanted = vec![];
    for text in &change.values {
        if change.secret || change.vault.is_some() {
            if text.contains('=') {
                return Err(Fail::usage(
                    "give only the variable name. Secret values are not typed on the command line, because shell history keeps them",
                )
                .into());
            }
            wanted.push((find::normal(text), None));
        } else {
            let (name, value) = pair(text)?;
            let secret = current(&doc.variables, &name).is_some_and(|at| doc.variables[at].secret);
            if secret && !is_vault_pointer(&value) {
                return Err(Fail::refused(format!(
                    "{name} is a secret variable. Add --secret and pass the value on stdin"
                ))
                .into());
            }
            check_plain(&name, &value, change.plain)?;
            wanted.push((name, Some(value)));
        }
    }
    if change.secret && wanted.len() > 1 && !io::stdin().is_terminal() {
        return Err(Fail::usage("only one secret variable can be set from stdin at a time").into());
    }
    let pointer = change.vault.as_ref().map(|item| {
        let name = item.trim();
        format!("{{{{vault:{name}}}}}")
    });
    for (name, value) in &wanted {
        // Store it first, so there is never a moment when the value has left the file and is kept nowhere.
        if change.secret {
            let secret = secret_value(name).await?;
            let db = space.keeper()?;
            space.remember(db)?;
            space.values(db)?.set(id, name, &secret.into(), true)?;
            db.forget_local_value(space.local_id(db)?, id, name)?;
        }
        let at = current(&doc.variables, name).unwrap_or_else(|| {
            doc.variables.push(VariableDoc {
                name: name.clone(),
                ..VariableDoc::default()
            });
            doc.variables.len() - 1
        });
        let variable = &mut doc.variables[at];
        if change.secret {
            variable.secret = true;
            variable.value = None;
        } else if let Some(pointer) = &pointer {
            variable.secret = true;
            variable.value = Some(pointer.clone().into());
        } else if let Some(value) = value {
            // Keep numbers and true/false as they are when the typed text changes nothing.
            if variable.value.as_ref().map(value_to_text).as_ref() != Some(value) {
                variable.value = Some(value.clone().into());
            }
        }
        if let Some(text) = &change.description {
            variable.description.clone_from(text);
        }
        variable.enabled = change.enable || (variable.enabled && !change.disable);
    }
    if doc != before {
        save(space, id, doc, &revision)?;
    }
    if !change.secret
        && let Some(db) = space.db()?
    {
        let workspace = space.local_id(db)?;
        for (name, value) in &wanted {
            // A stored value beats a vault reference, so leaving it would leave the vault unused.
            if pointer.is_some() || value.as_deref().is_some_and(is_vault_pointer) {
                db.remove_secret(&secret_owner(workspace, id), name)?;
            }
            if change.forget_local {
                db.forget_local_value(workspace, id, name)?;
            } else if pointer.is_none() && db.local_value(workspace, id, name)?.is_some() {
                out.note(&format!(
                    "Note: this machine holds its own value for {name}, and that value is still used. Add --forget-local to drop it"
                ));
            }
        }
    }
    let names: Vec<&str> = wanted.iter().map(|(name, _)| name.as_str()).collect();
    out.emit(&json!({"set": names}), || {
        format!("Set {}", names.join(", "))
    })
}

fn unset(space: &mut Space, out: &Out, id: &str, names: &[String]) -> Result<()> {
    let (mut doc, revision) = read(space, id)?;
    let known = seen(space, id, &doc.variables)?;
    let wanted: Vec<String> = names.iter().map(|name| find::normal(name)).collect();
    let unknown: Vec<&str> = wanted
        .iter()
        .filter(|name| !known.iter().any(|one| find::normal(&one.name) == **name))
        .map(String::as_str)
        .collect();
    if !unknown.is_empty() {
        let message = format!(
            "no variable named {}, nothing was removed",
            unknown.join(", ")
        );
        return Err(Fail::not_found(message).into());
    }
    let is_wanted = |name: &str| wanted.contains(&find::normal(name));
    let before = doc.variables.len();
    let gone: Vec<String> = known
        .iter()
        .filter(|one| is_wanted(&one.name))
        .map(|one| one.name.clone())
        .collect();
    doc.variables.retain(|one| !is_wanted(&one.name));
    if doc.variables.len() != before {
        save(space, id, doc, &revision)?;
    }
    forget(space, id, &gone)?;
    out.emit(&json!({"removed": wanted}), || {
        format!("Removed {}", wanted.join(", "))
    })
}
