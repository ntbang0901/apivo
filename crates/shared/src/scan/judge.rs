use std::path::Path;

use apivo_local::Db;
use apivo_scan::{Ignores, Scanner};
use apivo_store::{Doc, Field, Kind, MANIFEST, manifest_in, parse_file};

use super::{
    ScanStatus, Spot, custom_patterns, read_ignores, salt, scanner, spots, spots_in_comments,
    spots_in_headers, spots_in_text,
};
use crate::Error;

/// One place in an item, and whether it still has to be reported.
pub struct Mark {
    pub pointer: String,
    pub field: String,
    pub from: u32,
    /// Already marked as not a secret, accepted or revoked.
    pub muted: bool,
}

/// What is needed to decide whether a suspect place still has to be reported.
pub struct Judge {
    scanner: Scanner,
    ignores: Ignores,
    /// Why the workspace's dismiss list could not be read.
    pub problem: Option<String>,
    /// Values accepted or revoked, no longer reported while working.
    handled: Vec<String>,
    salt: String,
    workspace: String,
    manifest: &'static str,
}

impl Judge {
    /// `db` is missing when the machine has no app data yet, `root` when what is checked belongs to
    /// no workspace. `known` is the secret values this machine holds.
    pub fn new(
        db: Option<&Db>,
        workspace: &str,
        root: Option<&Path>,
        known: Vec<String>,
    ) -> Result<Self, Error> {
        let (ignores, problem) = match root.map(read_ignores) {
            Some(Ok(ignores)) => (ignores, None),
            Some(Err(error)) => (Ignores::default(), Some(error.to_string())),
            None => (Ignores::default(), None),
        };
        let (patterns, handled, salt) = match db {
            Some(db) => (custom_patterns(db)?, handled(db)?, salt(db)?),
            None => Default::default(),
        };
        Ok(Self {
            scanner: scanner(known, &patterns),
            ignores,
            problem,
            handled,
            salt,
            workspace: workspace.to_owned(),
            manifest: root.map_or(MANIFEST, manifest_in),
        })
    }

    fn is_muted(&self, item: &str, spot: &Spot) -> bool {
        self.ignores.covers(spot.value(), &spot.place(item))
            || self
                .handled
                .contains(&spot.key(&self.salt, &self.workspace, item))
    }

    fn loud(&self, item: &str, mut spots: Vec<Spot>) -> Vec<Spot> {
        spots.retain(|spot| !self.is_muted(item, spot));
        spots
    }

    /// Every place in an item, including those no longer reported.
    pub fn marks(&self, item: &str, doc: &Doc) -> Result<Vec<Mark>, Error> {
        let spots = spots(&self.scanner, doc)?.into_iter();
        Ok(spots
            .map(|spot| Mark {
                muted: self.is_muted(item, &spot),
                from: spot.from,
                pointer: spot.pointer,
                field: spot.field,
            })
            .collect())
    }

    /// The places in an item that still have to be reported.
    pub fn in_doc(&self, item: &str, doc: &Doc) -> Result<Vec<Spot>, Error> {
        Ok(self.loud(item, spots(&self.scanner, doc)?))
    }

    /// A file that cannot be read as an item is checked as raw text, and the app cannot fix it for
    /// the user.
    pub fn in_text(&self, path: &str, text: &str) -> Vec<Spot> {
        self.loud(path, spots_in_text(&self.scanner, path, text))
    }

    /// Hand-written comments in an item's file, referred to by path because they belong to no
    /// field.
    pub fn in_comments(&self, path: &str, text: &str, doc: &Doc) -> Result<Vec<Spot>, Error> {
        Ok(self.loud(path, spots_in_comments(&self.scanner, text, doc)?))
    }

    /// The headers of a preset, which lives in the manifest.
    pub fn in_headers(&self, headers: &[Field]) -> Vec<Spot> {
        self.loud(self.manifest, spots_in_headers(&self.scanner, headers))
    }

    /// Number of places still to report in the text of a `kind` file at `path`.
    pub fn count(&self, kind: Kind, path: &str, text: &str) -> Result<usize, Error> {
        let Ok(parsed) = parse_file(kind, text.as_bytes()) else {
            return Ok(self.in_text(path, text).len());
        };
        let id = parsed.id.unwrap_or_default();
        let inside = self.in_doc(&id, &parsed.doc)?.len();
        Ok(inside + self.in_comments(path, text, &parsed.doc)?.len())
    }
}

fn handled(db: &Db) -> Result<Vec<String>, Error> {
    let rows = db.scan_values()?.into_iter();
    let handled = rows.filter(|row| {
        matches!(
            ScanStatus::of(row),
            ScanStatus::Accepted | ScanStatus::Revoked
        )
    });
    Ok(handled.map(|row| row.key).collect())
}
