//! Prints every route, from the same list the server uses.

use std::path::Path;

use s1post_access::Act;
use serde_json::{Value, json};

use crate::{
    config::{Config, TlsMode},
    door::{Door, Endpoint, Target, error::Trouble},
    invite::Invite,
};

pub fn doors(data: &Path, as_json: bool) -> Result<String, Trouble> {
    let config = match data.join(crate::config::FILE).exists() {
        true => Config::load(data)?,
        false => Config::default(),
    };
    let protocol = match config.tls {
        TlsMode::Proxy => "HTTP sau proxy",
        _ => "HTTPS",
    };
    let endpoints = crate::endpoints();
    if as_json {
        let list: Vec<Value> = endpoints.iter().map(described).collect();
        let all = json!({
            "listen": config.listen.to_string(),
            "protocol": protocol,
            "doors": list,
        });
        return Ok(serde_json::to_string_pretty(&all)?);
    }
    let mut text = format!("Listening on {} over {protocol}.\n", config.listen);
    // Before setup there is no certificate to invite anyone with.
    if super::is_set_up(data)? {
        let invite = Invite::of(data, &config)?;
        if let Some(pin) = &invite.fingerprint {
            text += &format!("Certificate fingerprint: {pin}\n");
        }
        text += &format!("Invite link: {}\n", invite.link);
    }
    text.push('\n');
    for endpoint in &endpoints {
        text += &format!(
            "{:<7}{:<52}{}\n",
            endpoint.method.as_str(),
            endpoint.path,
            lock(endpoint.door)
        );
    }
    Ok(text.trim_end().to_owned())
}

fn lock(door: Door) -> String {
    match door {
        Door::Open(why) => format!("no key needed: {why}"),
        Door::Session => "any key, reaching only what it has rights to".into(),
        Door::Key(act, target) => {
            let place = match target {
                Target::Server => "on the server",
                Target::Team => "on the team",
                Target::Workspace => "on the workspace",
                Target::Removed => "on a deleted workspace",
                Target::Inside => "inside the workspace, checked item by item",
                Target::Item => "on the item",
            };
            format!("needs permission to {} {place}", name(act))
        }
    }
}

fn name(act: Act) -> &'static str {
    match act {
        Act::See => "see the name",
        Act::Read => "read",
        Act::Run => "run",
        Act::Comment => "comment",
        Act::Fork => "fork",
        Act::Export => "export",
        Act::Edit => "edit",
        Act::Create => "create",
        Act::Remove => "delete",
        Act::Deploy => "deploy",
        Act::Share => "share",
        Act::Publish => "publish",
        Act::Settings => "change settings",
        Act::Members => "manage members",
        Act::UseSecret => "use secrets",
        Act::RevealSecret => "reveal secrets",
        Act::ManageSecret => "manage secrets",
        Act::TeamMembers => "manage people",
        Act::TeamSettings => "change settings",
        Act::Keys => "manage API keys",
        Act::Audit => "view the audit log",
        Act::Billing => "view billing",
        Act::Groups => "manage groups",
        Act::CreateWorkspace => "create workspaces",
        Act::ApprovePublic => "approve public items",
        Act::Catalog => "manage the catalog",
        Act::Governance => "set policies",
        Act::ServerSettings => "change settings",
        Act::Backup => "back up",
    }
}

fn described(endpoint: &Endpoint) -> Value {
    let open = match endpoint.door {
        Door::Open(why) => Some(why),
        _ => None,
    };
    json!({
        "method": endpoint.method.as_str(),
        "path": endpoint.path,
        "lock": lock(endpoint.door),
        "openBecause": open,
        "says": endpoint.says,
    })
}
