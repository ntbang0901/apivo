use std::path::Path;

use s1post_local::Db;
use s1post_scan::{Ignores, Scanner};
use s1post_store::{Doc, Field, Kind, MANIFEST, parse_file};

use super::{
    ScanStatus, Spot, custom_patterns, read_ignores, salt, scanner, spots, spots_in_comments,
    spots_in_headers, spots_in_text,
};
use crate::Error;

/// Một chỗ trong phần tử, và có còn phải nhắc về nó không.
pub struct Mark {
    pub pointer: String,
    pub field: String,
    pub from: u32,
    /// Đã được nói là không phải bí mật, đã chấp nhận hay đã thu hồi.
    pub muted: bool,
}

/// Những gì cần để quyết định một chỗ nghi ngờ có còn phải nhắc không.
pub struct Judge {
    scanner: Scanner,
    ignores: Ignores,
    /// Vì sao danh sách bỏ qua của workspace không đọc được.
    pub problem: Option<String>,
    /// Những giá trị đã chấp nhận hay đã thu hồi, thôi nhắc khi đang làm việc.
    handled: Vec<String>,
    salt: String,
    workspace: String,
}

impl Judge {
    /// `db` thiếu khi máy chưa có dữ liệu của app, `root` thiếu khi thứ cần xét không thuộc workspace
    /// nào. `known` là những giá trị bí mật máy này đang giữ.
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

    /// Mọi chỗ trong một phần tử, kể cả những chỗ đã thôi nhắc.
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

    /// Những chỗ còn phải nhắc trong một phần tử.
    pub fn in_doc(&self, item: &str, doc: &Doc) -> Result<Vec<Spot>, Error> {
        Ok(self.loud(item, spots(&self.scanner, doc)?))
    }

    /// File không đọc được thành phần tử thì xét nguyên văn, và app không sửa hộ được.
    pub fn in_text(&self, path: &str, text: &str) -> Vec<Spot> {
        self.loud(path, spots_in_text(&self.scanner, path, text))
    }

    /// Chú thích viết tay trong file của phần tử, gọi theo đường dẫn vì chúng không thuộc ô nào.
    pub fn in_comments(&self, path: &str, text: &str, doc: &Doc) -> Result<Vec<Spot>, Error> {
        Ok(self.loud(path, spots_in_comments(&self.scanner, text, doc)?))
    }

    /// Những header của một mẫu, thứ nằm trong `s1post.yaml`.
    pub fn in_headers(&self, headers: &[Field]) -> Vec<Spot> {
        self.loud(MANIFEST, spots_in_headers(&self.scanner, headers))
    }

    /// Số chỗ còn phải nhắc trong chữ của một file `kind` nằm ở `path`.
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
