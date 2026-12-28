//! What a run will need with nobody there to give it: questions, vault, sign-ins, variables.

use std::collections::BTreeSet;

use s1post_core::{Scopes, value_to_text};
use s1post_local::{Key, VaultItem, vault_name};
use s1post_runner::{Beyond, items};

use super::{
    check::{CheckKind, CheckProblem, blocker, note},
    scripts::{using_vault, written_in},
    vault,
};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::{keystore::blocks_unattended, run::Planned, vault::VaultScripts},
    settings::ProxyMode,
};

fn locked_out(name: String) -> CheckProblem {
    let text = format!(
        "the vault is locked, so \"{name}\" is not available. Let the monitor keep a copy, or remove the vault password"
    );
    CheckProblem {
        names: vec![name],
        ..blocker(CheckKind::VaultLocked, text)
    }
}

/// Why an unattended run cannot take this item from the vault. `key` is `None` when the vault is
/// locked.
fn out_of_reach(
    ctx: &Ctx,
    monitor: &str,
    key: Option<&Key>,
    item: &VaultItem,
) -> Result<Option<CheckProblem>, ApiError> {
    if let Some(link) = &item.link {
        let why = blocks_unattended(ctx, key, item, link)?;
        return Ok(why.map(|why| CheckProblem {
            names: vec![item.name.clone()],
            ..blocker(CheckKind::Keystore, why)
        }));
    }
    let is_kept = || vault::copied(ctx, &ctx.space()?.id, monitor, item);
    Ok(match key.is_some() || is_kept()?.is_some() {
        true => None,
        false => Some(locked_out(item.name.clone())),
    })
}

pub(super) fn of_run(
    ctx: &Ctx,
    monitor: &str,
    planned: &[Planned],
    key: Option<&Key>,
) -> Result<Vec<CheckProblem>, ApiError> {
    let db = ctx.db();
    let mut found = vec![];
    let mut questions = BTreeSet::new();
    let mut vaulted = BTreeSet::new();
    let mut logins = BTreeSet::new();
    let mut unset = BTreeSet::new();
    let mut unallowed = BTreeSet::new();
    let mut scripted = BTreeSet::new();
    let never = ctx.settings().vault.scripts == VaultScripts::Never;
    let mut turned_off = false;
    for part in planned {
        let asked = part.ahead.questions.iter();
        questions.extend(
            asked
                .filter(|question| question.default.is_none())
                .map(|question| question.name.clone()),
        );
        vaulted.extend(part.ahead.vault.iter().map(|name| vault_name(name)));
        logins.extend(part.ahead.logins.iter().cloned());
        let written = written_in(&part.collection, &part.chosen);
        let scripts: Vec<String> = written.into_iter().map(|one| one.source).collect();
        unset.extend(without_value(part, &scripts));
    }
    for script in using_vault(ctx, planned)? {
        let names: Vec<String> = script.names.iter().map(|name| vault_name(name)).collect();
        scripted.extend(names.iter().cloned());
        turned_off |= never;
        if !never && !script.allowed {
            // A name built at run time cannot be listed, but the script still waits.
            unallowed.extend(match names.is_empty() {
                true => vec![String::new()],
                false => names,
            });
        }
    }
    for name in questions {
        let text = format!(
            "a request asks for \"{name}\" when sending and it has no default, and a monitor cannot ask anyone"
        );
        found.push(CheckProblem {
            names: vec![name],
            ..blocker(CheckKind::Question, text)
        });
    }
    // A script asking for a missing item gets "none", so only a locked vault blocks it.
    for name in scripted.difference(&vaulted) {
        let item = db
            .vault_item(name)?
            .filter(|item| item.enabled && item.has_value);
        if let Some(item) = item {
            found.extend(out_of_reach(ctx, monitor, key, &item)?);
        }
    }
    for name in vaulted {
        let item = db
            .vault_item(&name)?
            .filter(|item| item.enabled && item.has_value);
        let Some(item) = item else {
            let text =
                format!("the vault has no item \"{name}\", or the item is disabled or empty");
            found.push(CheckProblem {
                names: vec![name],
                ..blocker(CheckKind::VaultMissing, text)
            });
            continue;
        };
        found.extend(out_of_reach(ctx, monitor, key, &item)?);
    }
    if turned_off {
        let text =
            "a script uses the vault, and scripts are blocked from the vault in Settings > Vault";
        found.push(blocker(CheckKind::Script, text));
    }
    if !unallowed.is_empty() {
        let names: Vec<String> = unallowed
            .into_iter()
            .filter(|name| !name.is_empty())
            .collect();
        let text = "a script uses the vault but is not set to Always allow. Open the app, send \
                    that request once and choose Always allow, or review and allow with: s1post \
                    monitor vault <MONITOR> --allow-scripts";
        found.push(CheckProblem {
            names,
            ..blocker(CheckKind::Script, text)
        });
    }
    if !logins.is_empty() {
        let names: Vec<String> = logins.into_iter().collect();
        let text = format!(
            "{} needs a browser sign-in. When the token expires and cannot be refreshed, the monitor is blocked",
            names.join(", ")
        );
        found.push(note(CheckKind::Login, text, names));
    }
    if !unset.is_empty() {
        let names: Vec<String> = unset.into_iter().collect();
        let text = format!("no value yet for: {}", names.join(", "));
        found.push(note(CheckKind::Variable, text, names));
    }
    if let Some(proxy) = terminal_proxy(ctx) {
        found.push(note(CheckKind::Proxy, proxy, vec![]));
    }
    Ok(found)
}

/// Variables requests use that nothing gives a value. If a script mentions the name other than to
/// read it, assume it sets it, since false alarms make users stop reading the list.
fn without_value(part: &Planned, scripts: &[String]) -> BTreeSet<String> {
    // Dataset rows are not in memory, and every row has the same columns.
    let first = match part.data.listed().is_empty() {
        true => part.data.at(0, Beyond::Last).ok(),
        false => None,
    };
    let value_of = |name: &str| -> Option<String> {
        let Scopes {
            environment,
            collection,
            globals,
            ..
        } = &part.scopes;
        let mut layers =
            part.data
                .listed()
                .iter()
                .chain(&first)
                .chain([environment, collection, globals]);
        let found = layers.find_map(|scope| scope.find(name))?;
        let value = value_to_text(&found.value);
        let empty_secret = value.is_empty() && found.kind.as_deref() == Some("secret");
        (!empty_secret).then_some(value)
    };
    let mut missing = vec![];
    for item in items(&part.collection) {
        if item.id.as_ref().is_some_and(|id| part.chosen.contains(id)) {
            item.request.resolve(&value_of, &mut missing);
        }
    }
    let from_elsewhere = |name: &str| {
        name.starts_with(['$', '?'])
            || name.contains([':', '(', ' '])
            || scripts.iter().any(|script| may_set(script, name))
    };
    missing
        .into_iter()
        .filter(|name| !from_elsewhere(name))
        .collect()
}

/// A script mentions this name other than as `get("name")` or `has("name")`. The name must stand
/// alone: `token` is not inside `access_token`.
fn may_set(script: &str, name: &str) -> bool {
    let part_of_a_word =
        |next: Option<char>| next.is_some_and(|next| next.is_alphanumeric() || next == '_');
    let is_read = |before: &str| {
        let call = before.strip_suffix(['"', '\'', '`']).unwrap_or_default();
        let call = call.trim_end().strip_suffix('(').unwrap_or_default();
        [".get", ".has"]
            .iter()
            .any(|read| call.trim_end().ends_with(read))
    };
    script.match_indices(name).any(|(at, _)| {
        let before = &script[..at];
        !part_of_a_word(before.chars().next_back())
            && !part_of_a_word(script[at + name.len()..].chars().next())
            && !is_read(before)
    })
}

fn terminal_proxy(ctx: &Ctx) -> Option<String> {
    if ctx.settings().proxy.mode != ProxyMode::System {
        return None;
    }
    let name = [
        "HTTPS_PROXY",
        "HTTP_PROXY",
        "ALL_PROXY",
        "https_proxy",
        "http_proxy",
        "all_proxy",
    ]
    .into_iter()
    .find(|name| std::env::var_os(name).is_some_and(|value| !value.is_empty()))?;
    Some(format!(
        "the proxy comes from the terminal variable {name}, which background runs do not see. Set the proxy in Settings"
    ))
}
