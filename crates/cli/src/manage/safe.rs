//! Không ghi vào file giá trị trông như bí mật: file của workspace được commit lên Git, và lịch sử
//! shell giữ lại những gì đã gõ.

use s1post_runner::Redactor;
use s1post_shared::search::auth;

use crate::fail::Fail;

fn refuse(what: &str) -> Fail {
    Fail::refused(format!(
        "giá trị của {what} trông như bí mật nên không ghi vào file. Viết {{{{tên-biến}}}} rồi đặt bằng s1post env set <ENV> <tên-biến> --secret, hoặc dùng {{{{vault:mục}}}}"
    ))
}

/// Header, query param và ô của form.
pub fn field(name: &str, value: &str) -> Result<(), Fail> {
    if value.contains("{{") || Redactor::new().field(name, value) == value {
        return Ok(());
    }
    Err(refuse(name))
}

pub fn url(url: &str) -> Result<(), Fail> {
    if Redactor::new().url(url) == url {
        return Ok(());
    }
    Err(refuse("URL"))
}

/// Tham số của phần xác thực.
pub fn auth_param(name: &str, value: &str) -> Result<(), Fail> {
    if value.is_empty() || value.contains("{{") || !auth::is_secret(name) {
        return Ok(());
    }
    Err(refuse(name))
}
