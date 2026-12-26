//! Chỗ nghi là bí mật trong một tài liệu, và bộ tìm chuẩn bị cho workspace đang mở.

use s1post_core::value_to_text;
use s1post_runner::Redactor;
use s1post_scan::{Context, CustomPattern, Finding, Scanner, walk};
use s1post_store::{Doc, Workspace};

use crate::{ApiError, ctx::Ctx, values::Layer};

/// Khóa trong kho trạng thái của những mẫu người dùng tự viết.
pub(super) const PATTERNS: &str = "scanPatterns";

pub(super) struct Spot {
    /// JSON pointer tới ô.
    pub pointer: String,
    /// Cả chữ của ô. Không bao giờ ra khỏi phía Rust.
    text: String,
    /// Tên header, tham số hay biến của ô, trống khi ô không có tên.
    pub field: String,
    pub finding: Finding,
}

impl Spot {
    pub fn value(&self) -> &str {
        &self.text[self.finding.range.clone()]
    }

    /// Vị trí tính theo đơn vị UTF-16 như chuỗi của JavaScript.
    pub fn from(&self) -> u32 {
        units(&self.text[..self.finding.range.start])
    }

    pub fn to(&self) -> u32 {
        units(&self.text[..self.finding.range.end])
    }

    /// Chỗ đứng dùng để nhớ những giá trị quá ngắn để nhớ bằng mã băm.
    pub fn place(&self, item: &str) -> String {
        format!("{item}{}", self.pointer)
    }
}

fn units(text: &str) -> u32 {
    u32::try_from(text.encode_utf16().count()).unwrap_or(u32::MAX)
}

/// Các chỗ nghi ngờ trong những gì tài liệu này sẽ ghi ra file.
pub(super) fn spots(scanner: &Scanner, doc: &Doc) -> Result<Vec<Spot>, ApiError> {
    let value = serde_json::to_value(doc)
        .map_err(|error| ApiError::internal(format!("không đọc được phần tử: {error}")))?;
    let unwritten = unwritten(doc);
    let mut found = vec![];
    walk(&value, &mut |piece| {
        if unwritten.iter().any(|pointer| pointer == piece.pointer) {
            return;
        }
        let field = match piece.context {
            Context::Field(name) => name,
            Context::Url | Context::Text | Context::Code => "",
        };
        found.extend(
            scanner
                .scan(piece.text, piece.context)
                .into_iter()
                .map(|finding| Spot {
                    pointer: piece.pointer.to_owned(),
                    text: piece.text.to_owned(),
                    field: field.to_owned(),
                    finding,
                }),
        );
    });
    Ok(found)
}

/// Bản đang sửa có thể còn giá trị của biến bí mật, nhưng giá trị đó không được ghi ra file.
fn unwritten(doc: &Doc) -> Vec<String> {
    let variables = match doc {
        Doc::Collection(doc) => &doc.variables,
        Doc::Environment(doc) => &doc.variables,
        Doc::Folder(_) | Doc::Request(_) | Doc::WebSocket(_) => return vec![],
    };
    let secret = variables.iter().enumerate();
    secret
        .filter(|(_, variable)| variable.secret && variable.vault_item().is_none())
        .map(|(index, _)| format!("/variables/{index}/value"))
        .collect()
}

impl Ctx {
    /// Bộ tìm của workspace đang mở: cùng danh sách tên nhạy cảm với bộ che, biết các giá trị đang
    /// nằm trong biến bí mật và két, và các mẫu người dùng tự viết.
    pub(super) async fn secret_scanner(&self) -> Result<Scanner, ApiError> {
        let names = Redactor::new();
        let scanner = Scanner::new(move |name| names.field(name, "?") != "?");
        let patterns = self.custom_patterns()?;
        Ok(scanner.known(self.known_secrets().await?).custom(&patterns))
    }

    pub(super) fn custom_patterns(&self) -> Result<Vec<CustomPattern>, ApiError> {
        let saved = self.db().state("", PATTERNS)?;
        // Danh sách do bản khác ghi mà bản này không đọc được thì coi như trống.
        Ok(saved
            .and_then(|value| serde_json::from_value(value).ok())
            .unwrap_or_default())
    }

    async fn known_secrets(&self) -> Result<Vec<String>, ApiError> {
        let read = |files: &mut Workspace| {
            let ids = files.environments().iter().chain(files.collections());
            let layers = ids.filter_map(|id| Layer::read(files, id));
            Ok(layers.chain([Layer::globals(files)]).collect::<Vec<_>>())
        };
        let mut known = vec![];
        for layer in self.files(read).await? {
            let secrets = self.merge(&layer)?.scope.values.into_iter();
            let secrets = secrets.filter(|variable| variable.kind.as_deref() == Some("secret"));
            known.extend(secrets.map(|variable| value_to_text(&variable.value)));
        }
        let items = self.db().vault_items()?;
        if items.iter().any(|item| item.has_value)
            // Két đang khóa thì thôi: không đòi mật khẩu chỉ để dò.
            && let Some(key) = self.app.vault_key().await?
        {
            for item in items.iter().filter(|item| item.has_value) {
                known.extend(self.db().vault_value(&key, &item.id)?);
            }
        }
        Ok(known)
    }
}
