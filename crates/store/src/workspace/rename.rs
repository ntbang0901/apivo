//! Moving a workspace made under the earlier name to the current file names, when the user asks.

use std::fs;

use super::{
    EARLIER_MANIFEST, EARLIER_SHARED_FILE, FORMAT, MANIFEST, Manifest, SHARED_FILE, StoreError,
    Workspace, disk,
};

/// The lines that keep the scan list in Git when a pattern for temporary files would hide it.
const EARLIER_EXCEPTION: &str = "!.s1post-scan";

impl Workspace {
    /// Renames `s1post.yaml` and the scan list beside it. The earlier version no longer finds the
    /// workspace afterwards.
    pub fn rename_manifest(&mut self) -> Result<(), StoreError> {
        let from = self.root.join(EARLIER_MANIFEST);
        let to = self.root.join(MANIFEST);
        if to.exists() {
            return Err(StoreError::Refused(format!(
                "{MANIFEST} is already there, so nothing was renamed"
            )));
        }
        let manifest = Self::read_manifest(&self.root)?;
        let text = String::from_utf8(disk::read(&from)?)
            .map_err(|_| StoreError::Broken(format!("{EARLIER_MANIFEST} is not UTF-8 text")))?;
        let list = self.root.join(EARLIER_SHARED_FILE);
        let new_list = self.root.join(SHARED_FILE);
        if list.is_file() && !new_list.exists() {
            fs::rename(&list, &new_list).map_err(disk::at(&list))?;
        }
        let renamed = renamed(&text, manifest)?;
        // The new file is complete before the old one goes: a crash in between leaves both, and the
        // current one wins.
        disk::write(&to, &renamed)?;
        fs::remove_file(&from).map_err(disk::at(&from))?;
        self.keep_list_in_git()?;
        self.reload_manifest()?;
        Ok(())
    }

    fn keep_list_in_git(&self) -> Result<(), StoreError> {
        let path = self.root.join(".gitignore");
        let Ok(mut text) = fs::read_to_string(&path) else {
            return Ok(());
        };
        if !text.lines().any(|line| line.trim() == EARLIER_EXCEPTION) {
            return Ok(());
        }
        if !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&format!(".apivo-*\n!{SHARED_FILE}\n"));
        disk::write(&path, &text)
    }
}

/// The same manifest under the current key. Only that key changes, so comments and the order of
/// keys stay, unless the text is laid out so that the key cannot be replaced in place.
fn renamed(text: &str, manifest: Manifest) -> Result<String, StoreError> {
    let wanted = manifest.stamped(MANIFEST);
    let edited = renamed_key(text);
    if Manifest::parse(&edited).as_ref() == Some(&wanted) {
        return Ok(edited);
    }
    disk::to_yaml(&wanted)
}

/// `s1post: 1` at the start of a line becomes `apivo: 1`, or that line is added.
fn renamed_key(text: &str) -> String {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut has_key = false;
    let lines = text.split_inclusive('\n').map(|line| {
        let Some(rest) = line.strip_prefix("s1post:") else {
            return line.to_owned();
        };
        has_key = true;
        format!("apivo:{rest}")
    });
    let renamed: String = lines.collect();
    if has_key {
        renamed
    } else {
        format!("apivo: {FORMAT}\n{renamed}")
    }
}
