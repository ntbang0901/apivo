//! Chỗ nghi là bí mật trong một tài liệu, và bộ tìm chuẩn bị cho workspace đang mở.

use s1post_core::value_to_text;
use s1post_runner::Redactor;
use s1post_scan::{
    Context, CustomPattern, Finding, NamedField, PATTERNS_KEY, SHORT, Scanner, comments, hash,
    new_salt, walk,
};
use s1post_store::{Doc, Field, MANIFEST, Manifest, Workspace};
use serde_json::Value;

use crate::{ApiError, ctx::Ctx, values::Layer};

/// Muối của máy này, để mã băm trong kết quả quét không đối chiếu được giữa hai máy.
const SALT: &str = "scanSalt";

pub(super) struct Spot {
    /// JSON pointer tới ô, trống khi xét nguyên văn cả file.
    pub pointer: String,
    /// Tên header, tham số hay biến của ô, trống khi ô không có tên.
    pub field: String,
    /// Tên mẫu header chứa ô, trống ở mọi chỗ khác.
    pub preset: String,
    pub finding: Finding,
    /// Không bao giờ ra khỏi phía Rust.
    value: String,
    /// Vị trí trong ô, tính theo đơn vị UTF-16.
    pub from: u32,
    pub to: u32,
}

impl Spot {
    pub fn value(&self) -> &str {
        &self.value
    }

    /// Chỗ đứng dùng để nhớ những giá trị quá ngắn để nhớ bằng mã băm. `item` là ID của phần tử,
    /// hoặc đường dẫn khi xét nguyên văn cả file.
    pub fn place(&self, item: &str) -> String {
        format!("{item}{}", self.pointer)
    }

    /// Cách gọi giá trị này trong kết quả quét của máy. Giá trị ngắn thì mỗi chỗ là một giá trị.
    pub fn key(&self, salt: &str, workspace: &str, item: &str) -> String {
        if self.value.chars().count() >= SHORT {
            hash(salt, &self.value)
        } else {
            format!("{workspace}/{}:{}", self.place(item), self.from)
        }
    }
}

/// Độ dài tính theo đơn vị UTF-16 như chuỗi của JavaScript.
pub(super) fn units(text: &str) -> u32 {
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
        found.extend(read(scanner, piece.text, piece.context, piece.pointer));
    });
    Ok(found)
}

/// Các chỗ nghi ngờ khi đọc nguyên văn file `path`, vì nó không phải phần tử hay đang hỏng.
pub(super) fn spots_in_text(scanner: &Scanner, path: &str, text: &str) -> Vec<Spot> {
    let manifest = (path == MANIFEST).then(|| Manifest::parse(text)).flatten();
    let Some(manifest) = manifest else {
        let is_code = path.ends_with(".js");
        let context = if is_code {
            Context::Code
        } else {
            Context::Text
        };
        return read(scanner, text, context, "");
    };
    let presets = manifest.header_presets.iter();
    let fields = presets.flat_map(|preset| {
        preset.headers.iter().map(|header| NamedField {
            owner: &preset.name,
            name: &header.name,
            value: header.value.as_deref().unwrap_or_default(),
        })
    });
    let found = scanner.scan_with_fields(text, fields).into_iter();
    found
        .map(|one| Spot {
            pointer: String::new(),
            field: one.field.map_or("", |field| field.name).to_owned(),
            preset: one.field.map_or("", |field| field.owner).to_owned(),
            value: one.value,
            from: units(&text[..one.finding.range.start]),
            to: units(&text[..one.finding.range.end]),
            finding: one.finding,
        })
        .collect()
}

/// Các chỗ nghi ngờ trong những header của một mẫu.
pub(super) fn spots_in_headers(scanner: &Scanner, headers: &[Field]) -> Vec<Spot> {
    let written = headers.iter().flat_map(|header| {
        let value = header.value.as_deref().unwrap_or_default();
        read(scanner, value, Context::Field(&header.name), "")
    });
    written.collect()
}

/// Các chỗ nghi ngờ trong chú thích viết tay của file chứa `doc`. Như khi xét nguyên văn, app không sửa
/// hộ được những chỗ này.
pub(super) fn spots_in_comments(
    scanner: &Scanner,
    text: &str,
    doc: &Doc,
) -> Result<Vec<Spot>, ApiError> {
    let mut found = vec![];
    for (at, said) in comments(text) {
        let inside = read(scanner, said, Context::Text, "");
        if inside.is_empty() {
            continue;
        }
        let before = units(&text[..at]);
        found.extend(inside.into_iter().map(|spot| Spot {
            from: before + spot.from,
            to: before + spot.to,
            ..spot
        }));
    }
    if !found.is_empty() {
        let value = serde_json::to_value(doc)
            .map_err(|error| ApiError::internal(format!("không đọc được phần tử: {error}")))?;
        // Dấu `#` trong mô tả hay trong mã không mở chú thích, và những ô đó đã được xét rồi.
        walk(&value, &mut |piece| {
            found.retain(|spot| !piece.text.contains(&spot.value))
        });
    }
    Ok(found)
}

fn read(scanner: &Scanner, text: &str, context: Context<'_>, pointer: &str) -> Vec<Spot> {
    // Một body dài có thể có hàng nghìn chỗ, nên vị trí được cộng dồn chứ không đếm lại từ đầu.
    let (mut at, mut passed) = (0, 0);
    let mut until = |end: usize| {
        passed += units(&text[at..end]);
        at = end;
        passed
    };
    let findings = scanner.scan(text, context).into_iter();
    findings
        .map(|finding| Spot {
            pointer: pointer.to_owned(),
            field: context.name().to_owned(),
            preset: String::new(),
            value: text[finding.range.clone()].to_owned(),
            from: until(finding.range.start),
            to: until(finding.range.end),
            finding,
        })
        .collect()
}

/// Bản đang sửa có thể còn giá trị của biến bí mật, nhưng giá trị đó không được ghi ra file.
fn unwritten(doc: &Doc) -> Vec<String> {
    let variables = match doc {
        Doc::Collection(doc) => &doc.variables,
        Doc::Environment(doc) => &doc.variables,
        Doc::Folder(_)
        | Doc::Request(_)
        | Doc::WebSocket(_)
        | Doc::Grpc(_)
        | Doc::Dataset(_)
        | Doc::Mock(_) => {
            return vec![];
        }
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
        self.secret_scanner_with(self.known_secrets().await?)
    }

    pub(super) fn secret_scanner_with(&self, known: Vec<String>) -> Result<Scanner, ApiError> {
        let names = Redactor::new();
        let scanner = Scanner::new(move |name| names.field(name, "?") != "?");
        Ok(scanner.known(known).custom(&self.custom_patterns()?))
    }

    pub(super) fn scan_salt(&self) -> Result<String, ApiError> {
        if let Some(Value::String(salt)) = self.db().state("", SALT)? {
            return Ok(salt);
        }
        let salt = new_salt();
        self.db()
            .set_state("", SALT, Some(&Value::from(salt.clone())))?;
        Ok(salt)
    }

    pub(super) fn custom_patterns(&self) -> Result<Vec<CustomPattern>, ApiError> {
        let saved = self.db().state("", PATTERNS_KEY)?;
        // Danh sách do bản khác ghi mà bản này không đọc được thì coi như trống.
        Ok(saved
            .and_then(|value| serde_json::from_value(value).ok())
            .unwrap_or_default())
    }

    pub(super) async fn known_secrets(&self) -> Result<Vec<String>, ApiError> {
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
