//! The address and invite link again, without the list of routes around them.

use std::path::Path;

use crate::{config::Config, door::error::Trouble, invite::Invite};

pub fn invite(data: &Path) -> Result<String, Trouble> {
    if !super::is_set_up(data)? {
        return Err(Trouble::conflict(&format!(
            "{} has not been set up yet; run {} first",
            data.display(),
            super::typed_once(data, "setup")
        )));
    }
    let config = Config::load(data)?;
    let invite = Invite::of(data, &config)?;
    let mut text = format!("Address: {}\n", config.address());
    if let Some(pin) = &invite.fingerprint {
        text += &format!("Certificate fingerprint: {pin}\n");
    }
    text += &format!("Invite link: {}", invite.link);
    Ok(text)
}
