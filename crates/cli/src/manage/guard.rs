//! Hardcoded secrets an edit is about to add to a file, judged at the level chosen in the app for this
//! workspace.

use anyhow::Result;
use s1post_shared::{
    export::PlainSecret,
    scan::{self, Judge, ScanMode, has_vault_values, secret_values, vault_values},
    values::Layer,
};
use s1post_store::Doc;

use super::{export::spot, find, out::Out, space::Space};
use crate::fail::Fail;

impl Space {
    pub fn scan_mode(&self) -> Result<ScanMode> {
        Ok(match self.db()? {
            Some(db) => ScanMode::read(db, self.local_id(db)?)?,
            None => ScanMode::default(),
        })
    }

    /// The same checker as the app: custom patterns, ignore list and accepted values.
    pub fn judge(&self) -> Result<Judge> {
        let root = Some(self.files.root());
        let Some(db) = self.db()? else {
            return Ok(Judge::new(None, "", root, vec![])?);
        };
        // An unreadable store only loses the check for known values.
        let known = self.known_secrets(db).unwrap_or_default();
        Ok(Judge::new(Some(db), self.local_id(db)?, root, known)?)
    }

    fn known_secrets(&self, db: &s1post_local::Db) -> Result<Vec<String>> {
        let mut known = secret_values(self.values(db)?, &Layer::all(&self.files))?;
        // A locked vault is left alone: no password prompt just to scan.
        if has_vault_values(db)?
            && let Some(key) = db.vault_key()?
        {
            known.extend(vault_values(db, &key)?);
        }
        Ok(known)
    }
}

/// Call right before writing. A blocking workspace refuses; a warning one returns a notice to print after
/// the write. As in the app, only what is added compared with the file is judged.
pub fn check(space: &Space, id: &str, new: &Doc) -> Result<Option<String>> {
    let mode = space.scan_mode()?;
    if !mode.is_active(space.files.root()) {
        return Ok(None);
    }
    let judge = space.judge()?;
    let found = judge.in_doc(id, new)?;
    if found.is_empty() {
        return Ok(None);
    }
    let old = match space.files.get(id) {
        Ok(entry) => judge.in_doc(id, &entry.doc)?,
        Err(_) => vec![],
    };
    if found.len() <= old.len() {
        return Ok(None);
    }
    let is_added = |one: &&scan::Spot| !old.iter().any(|before| before.value() == one.value());
    let mut added: Vec<_> = found.iter().filter(is_added).collect();
    if added.is_empty() {
        added.extend(&found);
    }
    let name = match space.files.get(id) {
        Ok(_) => find::address(&space.files, id),
        Err(_) => new.name().to_owned(),
    };
    let places = added
        .into_iter()
        .map(|one| spot(&PlainSecret::at(id, &name, one)));
    let places = lines(places);
    if mode == ScanMode::Block {
        return Err(Fail::refused(format!(
            "this workspace blocks hardcoded secrets, so nothing was written:\n{places}\n{HOW}"
        ))
        .into());
    }
    Ok(Some(format!(
        "This looks like a hardcoded secret, and it is now in the file:\n{places}\n{HOW}"
    )))
}

pub const HOW: &str = "Replace it with {{variable-name}} and set the value with s1post env set <ENV> <variable-name> --secret, or mark it in the app as not a secret";

pub fn lines(places: impl Iterator<Item = String>) -> String {
    let lines: Vec<_> = places.map(|place| format!("  {place}")).collect();
    lines.join("\n")
}

/// Prints the notice from `check`, once the write is done.
pub fn remind(out: &Out, said: Option<String>) {
    if let Some(said) = said {
        out.note(&said);
    }
}
