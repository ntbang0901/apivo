//! Finds a request the way the user refers to it in `{{$response(...)}}` and in authorization.

use s1post_model::Collection;

use crate::{Doc, StoreError, Workspace, collection_to_model};

/// Splits `Name #start-of-ID` into name and ID prefix. This notation belongs to the engine.
pub type SplitKey = fn(&str) -> Option<(&str, &str)>;

impl Workspace {
    /// An ID wins, then the ID prefix the selector writes after the name, then the name.
    pub fn find_request(&self, key: &str, split: SplitKey) -> Result<Option<String>, StoreError> {
        if self.get(key).is_ok() {
            return Ok(Some(key.to_owned()));
        }
        let (name, prefix) = split(key).map_or((key, None), |(name, id)| (name, Some(id)));
        let mut by_id = vec![];
        let mut by_name = vec![];
        let mut waiting = self.collections().to_vec();
        while let Some(id) = waiting.pop() {
            let entry = self.get(&id)?;
            waiting.extend(entry.children.iter().cloned());
            let Doc::Request(doc) = entry.doc.as_ref() else {
                continue;
            };
            if prefix.is_some_and(|prefix| id.starts_with(prefix)) {
                by_id.push(id.clone());
            }
            if doc.name == name {
                by_name.push(id);
            }
        }
        for found in [by_id, by_name] {
            match found.as_slice() {
                [] => {}
                [only] => return Ok(Some(only.clone())),
                _ => {
                    return Err(StoreError::Refused(format!(
                        "several requests are named \"{name}\". Pick one again with the response \
                            selector so it points at exactly one"
                    )));
                }
            }
        }
        Ok(None)
    }

    /// The collection holding this request and its ID, for the engine to read. `None` when absent
    /// or the name is ambiguous.
    pub fn request_at_home(&self, key: &str, split: SplitKey) -> Option<(Collection, String)> {
        let id = self.find_request(key, split).ok()??;
        let top = self.lineage(&id).last()?.id.clone();
        Some((collection_to_model(&self.tree(&top).ok()?), id))
    }
}
