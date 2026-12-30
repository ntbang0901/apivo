//! `key.sealed`: the server's key and the key of its certificate, wrapped with a recovery code only
//! the owner holds. The server keeps the wrapped copy, never the code, so backups can only copy it.

use std::{fs, path::Path};

use apivo_local::{new_recovery_code, normal_recovery_code, open_with, seal_with};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};

use crate::{data::open, door::error::Trouble, tls};

pub const FILE: &str = "key.sealed";
const PLACE: &str = "server";

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Plain {
    key: String,
    /// Absent when the certificate is the owner's own, or a proxy holds it.
    tls_key: Option<String>,
}

pub struct Keys {
    pub key: Vec<u8>,
    pub tls_key: Option<Vec<u8>>,
}

/// Wraps the keys now in `data` with a new code and returns that code, which is shown once.
pub fn write(data: &Path) -> Result<String, Trouble> {
    let code = new_recovery_code().map_err(wrong)?;
    write_with(data, &code)?;
    Ok(code)
}

/// Wraps the keys now in `data` with a code the owner already has.
pub fn write_with(data: &Path, code: &str) -> Result<(), Trouble> {
    let own = tls::own_files(data).1;
    let plain = Plain {
        key: STANDARD.encode(fs::read(data.join("key"))?),
        tls_key: match own.exists() {
            true => Some(STANDARD.encode(fs::read(own)?)),
            false => None,
        },
    };
    let text = serde_json::to_string(&plain)?;
    let sealed = seal_with(&normal_recovery_code(code), PLACE, &text).map_err(wrong)?;
    // Renamed into place, so an interruption never leaves half a file for the backups to copy.
    let draft = data.join("key.sealed.new");
    open::private_file(&draft, &serde_json::to_vec(&sealed)?)?;
    fs::rename(draft, data.join(FILE))?;
    Ok(())
}

pub fn read(sealed: &[u8], code: &str) -> Result<Keys, Trouble> {
    let damaged = || Trouble::invalid("the sealed keys in this backup are damaged");
    let sealed = serde_json::from_slice(sealed).map_err(|_| damaged())?;
    let text = open_with(&normal_recovery_code(code), PLACE, &sealed).map_err(|_| {
        Trouble::invalid("that recovery code does not open this backup; check it and try again")
    })?;
    let plain: Plain = serde_json::from_str(&text).map_err(|_| damaged())?;
    let bytes = |text: &str| STANDARD.decode(text).map_err(|_| damaged());
    Ok(Keys {
        key: bytes(&plain.key)?,
        tls_key: plain.tls_key.as_deref().map(bytes).transpose()?,
    })
}

fn wrong(error: apivo_local::DbError) -> Trouble {
    Trouble::Internal(error.to_string())
}
