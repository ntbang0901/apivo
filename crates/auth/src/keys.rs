use openssl::pkey::{PKey, Private};

use crate::{AuthError, crypto::base64_lenient, query::decode};

/// Đọc khóa riêng: PEM (PKCS#8, PKCS#1, SEC1), base64 của DER, hoặc `data:` URI của ASAP.
///
/// PEM được tự tách thay vì giao cho OpenSSL, vì khóa dán vào ô nhập hay lưu trong biến thường
/// mất xuống dòng, hoặc xuống dòng thành hai chữ `\n`.
pub fn load(text: &str) -> Result<PKey<Private>, AuthError> {
    let text = text.replace("\\r", "").replace("\\n", "\n");
    let encoded = if let Some((_, data)) = data_uri(&text) {
        data
    } else if text.contains("-----BEGIN") {
        pem_body(&text)?
    } else {
        &text
    };
    PKey::private_key_from_der(&base64_lenient(encoded)).map_err(|_| broken())
}

/// Tên khóa ghi trong `data:application/pkcs8;kid=...;base64,`, và phần dữ liệu.
fn data_uri(text: &str) -> Option<(Option<String>, &str)> {
    let (head, data) = text.trim().strip_prefix("data:")?.split_once(',')?;
    let kid = head
        .split(';')
        .find_map(|field| field.trim().strip_prefix("kid="))
        .map(|kid| String::from_utf8_lossy(&decode(kid, false)).into_owned());
    Some((kid, data))
}

/// Khóa dạng `data:` mang sẵn tên, và tên đó phải trùng `kid` sẽ gửi đi.
pub fn check_kid(text: &str, kid: &str) -> Result<(), AuthError> {
    match data_uri(text) {
        Some((Some(own), _)) if own != kid => Err(AuthError::Invalid(
            "kid đã nhập khác kid ghi trong khóa riêng".into(),
        )),
        _ => Ok(()),
    }
}

fn pem_body(text: &str) -> Result<&str, AuthError> {
    let mut found_other = false;
    for block in text.split("-----BEGIN ").skip(1) {
        let Some((label, rest)) = block.split_once("-----") else {
            continue;
        };
        let body = rest.split("-----END").next().unwrap_or(rest);
        if label.starts_with("ENCRYPTED") || body.contains("ENCRYPTED") {
            return Err(AuthError::Invalid(
                "khóa riêng có mật khẩu, chưa hỗ trợ; hãy đổi sang khóa không mật khẩu".into(),
            ));
        }
        if label.ends_with("PRIVATE KEY") {
            return Ok(body);
        }
        found_other = true;
    }
    Err(if found_other {
        AuthError::Invalid("đây là khóa công khai hoặc chứng chỉ, cần khóa riêng".into())
    } else {
        broken()
    })
}

fn broken() -> AuthError {
    AuthError::Invalid("khóa riêng không đọc được, cần PEM dạng PKCS#8".into())
}
