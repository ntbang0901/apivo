//! Bí mật viết thẳng mà một lệnh sửa sắp thêm vào file, xét theo mức đã chọn trong app cho workspace
//! này.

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

    /// Bộ xét giống của app: cùng mẫu riêng, danh sách bỏ qua và những giá trị đã chấp nhận.
    pub fn judge(&self) -> Result<Judge> {
        let root = Some(self.files.root());
        let Some(db) = self.db()? else {
            return Ok(Judge::new(None, "", root, vec![])?);
        };
        // Kho không mở được thì chỉ mất phần dò giá trị đã biết.
        let known = self.known_secrets(db).unwrap_or_default();
        Ok(Judge::new(Some(db), self.local_id(db)?, root, known)?)
    }

    fn known_secrets(&self, db: &s1post_local::Db) -> Result<Vec<String>> {
        let mut known = secret_values(self.values(db)?, &Layer::all(&self.files))?;
        // Két đang khóa thì thôi: không đòi mật khẩu chỉ để dò.
        if has_vault_values(db)?
            && let Some(key) = db.vault_key()?
        {
            known.extend(vault_values(db, &key)?);
        }
        Ok(known)
    }
}

/// Gọi ngay trước khi ghi. Workspace đang chặn thì từ chối, đang nhắc thì trả về lời nhắc để in sau
/// khi ghi xong. Như trong app, chỉ xét những gì được thêm vào so với bản đang có trong file.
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
            "workspace này đang chặn bí mật viết thẳng nên chưa ghi gì:\n{places}\n{HOW}"
        ))
        .into());
    }
    Ok(Some(format!(
        "Trông như bí mật viết thẳng, và đang nằm trong file:\n{places}\n{HOW}"
    )))
}

pub const HOW: &str = "Thay bằng {{tên-biến}} rồi đặt giá trị bằng s1post env set <ENV> <tên-biến> --secret, hoặc nói trong app rằng đó không phải bí mật";

pub fn lines(places: impl Iterator<Item = String>) -> String {
    let lines: Vec<_> = places.map(|place| format!("  {place}")).collect();
    lines.join("\n")
}

/// In lời nhắc của `check`, sau khi đã ghi xong.
pub fn remind(out: &Out, said: Option<String>) {
    if let Some(said) = said {
        out.note(&said);
    }
}
