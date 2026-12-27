//! Chỗ nghi là bí mật trong một tài liệu.

use s1post_scan::{Context, Finding, NamedField, SHORT, Scanner, comments, hash, walk};
use s1post_store::{Doc, Field, MANIFEST, Manifest};

use crate::Error;

pub struct Spot {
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
pub fn units(text: &str) -> u32 {
    u32::try_from(text.encode_utf16().count()).unwrap_or(u32::MAX)
}

/// Các chỗ nghi ngờ trong những gì tài liệu này sẽ ghi ra file.
pub fn spots(scanner: &Scanner, doc: &Doc) -> Result<Vec<Spot>, Error> {
    let value = serde_json::to_value(doc)
        .map_err(|error| Error::internal(format!("không đọc được phần tử: {error}")))?;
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

/// Các chỗ nghi ngờ khi đọc nguyên văn file `path`, vì nó không phải phần tử hay đang hỏng. Các mẫu
/// header trong `s1post.yaml` thì tên header cho biết ô nào giữ bí mật.
pub fn spots_in_text(scanner: &Scanner, path: &str, text: &str) -> Vec<Spot> {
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
pub fn spots_in_headers(scanner: &Scanner, headers: &[Field]) -> Vec<Spot> {
    let written = headers.iter().flat_map(|header| {
        let value = header.value.as_deref().unwrap_or_default();
        read(scanner, value, Context::Field(&header.name), "")
    });
    written.collect()
}

/// Các chỗ nghi ngờ trong chú thích viết tay của file chứa `doc`. Như khi xét nguyên văn, app không sửa
/// hộ được những chỗ này.
pub fn spots_in_comments(scanner: &Scanner, text: &str, doc: &Doc) -> Result<Vec<Spot>, Error> {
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
            .map_err(|error| Error::internal(format!("không đọc được phần tử: {error}")))?;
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
