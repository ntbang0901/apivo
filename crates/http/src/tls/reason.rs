//! Đổi lỗi của OpenSSL thành câu tiếng Việt nói rõ phải làm gì.

use std::{cmp::Ordering, io};

use openssl::{
    asn1::Asn1Time,
    error::ErrorStack,
    ssl::Error,
    x509::{X509Ref, X509StoreContextRef},
};

use super::info::alt_names;
use crate::error::{explain, tagged};

/// Lý do chuỗi chứng chỉ không được chấp nhận.
pub(super) fn from_chain(chain: &X509StoreContextRef, host: &str) -> String {
    let error = chain.error();
    let first = chain.chain().and_then(|list| list.get(0));
    let leaf = first.or_else(|| chain.current_cert());
    let alone = chain.chain().is_none_or(|list| list.len() < 2);
    let (reason, code) = match error.as_raw() {
        // Vừa hết hạn vừa không tin được: gia hạn là việc phải làm dù có tin CA hay không.
        18..=21 if leaf.is_some_and(is_expired) => (
            format!("{}, và máy cũng không tin nơi đã ký nó", expired(leaf)),
            "CERT_HAS_EXPIRED",
        ),
        2 => ("không tìm thấy CA đã ký chứng chỉ".into(), "UNABLE_TO_GET_ISSUER_CERT"),
        7 => ("chữ ký trên chứng chỉ không đúng".into(), "CERT_SIGNATURE_FAILURE"),
        9 => ("chứng chỉ chưa tới ngày có hiệu lực, hoặc đồng hồ máy bị sai".into(), "CERT_NOT_YET_VALID"),
        10 => (expired(leaf), "CERT_HAS_EXPIRED"),
        18 => ("chứng chỉ tự ký, không có trong danh sách tin cậy".into(), "DEPTH_ZERO_SELF_SIGNED_CERT"),
        19 => ("không tin CA: chuỗi chứng chỉ kết thúc ở một CA lạ".into(), "SELF_SIGNED_CERT_IN_CHAIN"),
        20 => (
            "không tin CA: máy không có CA đã ký chứng chỉ này, hoặc server quên gửi chứng chỉ trung gian".into(),
            // Node tách hai trường hợp theo việc server có gửi kèm chứng chỉ nào khác không.
            if alone { "UNABLE_TO_VERIFY_LEAF_SIGNATURE" } else { "UNABLE_TO_GET_ISSUER_CERT_LOCALLY" },
        ),
        21 => ("không tin CA: không kiểm tra được chữ ký của chứng chỉ".into(), "UNABLE_TO_VERIFY_LEAF_SIGNATURE"),
        23 => ("chứng chỉ đã bị thu hồi".into(), "CERT_REVOKED"),
        62 | 64 => (wrong_name(leaf, host), "ERR_TLS_CERT_ALTNAME_INVALID"),
        _ => (format!("chứng chỉ không hợp lệ: {}", error.error_string()), "CERT_UNTRUSTED"),
    };
    tagged(&reason, code)
}

fn is_expired(cert: &X509Ref) -> bool {
    let now = Asn1Time::days_from_now(0);
    now.is_ok_and(|now| cert.not_after().compare(&now).is_ok_and(Ordering::is_lt))
}

fn expired(leaf: Option<&X509Ref>) -> String {
    match leaf.filter(|leaf| is_expired(leaf)) {
        Some(leaf) => format!("chứng chỉ đã hết hạn từ {}", leaf.not_after()),
        None => "một CA trong chuỗi chứng chỉ đã hết hạn".into(),
    }
}

fn wrong_name(leaf: Option<&X509Ref>, host: &str) -> String {
    let names = leaf.map(alt_names).unwrap_or_default();
    if names.is_empty() {
        return format!("sai tên miền: chứng chỉ không cấp cho {host}");
    }
    let shown = names[..names.len().min(5)].join(", ");
    let more = if names.len() > 5 { ", …" } else { "" };
    format!("sai tên miền: chứng chỉ cấp cho {shown}{more}, không phải {host}")
}

pub(super) fn from_handshake(error: &Error) -> String {
    if let Some(io) = error.io_error() {
        return match io.kind() {
            io::ErrorKind::ConnectionReset | io::ErrorKind::UnexpectedEof => cut_off(),
            _ => explain(io),
        };
    }
    match error.ssl_error() {
        Some(stack) if !stack.errors().is_empty() => from_stack(stack),
        _ => cut_off(),
    }
}

fn cut_off() -> String {
    let reason = "server đóng kết nối giữa lúc bắt tay; có thể nó không nhận phiên bản TLS hoặc bộ mã nào đang bật";
    tagged(reason, "ECONNRESET")
}

pub(super) fn from_stack(stack: &ErrorStack) -> String {
    let raw = stack
        .errors()
        .iter()
        .find_map(|e| e.reason())
        .unwrap_or("lỗi không rõ của OpenSSL");
    let has = |text: &str| raw.contains(text);
    if has("wrong version number") || has("http request") || has("packet length too long") {
        let reason = "cổng này không nói TLS, hãy thử lại với http://";
        return tagged(reason, "EPROTO");
    }
    let hint = if has("certificate required") {
        "server đòi chứng chỉ client"
    } else if has("alert handshake failure") {
        "server từ chối: không có bộ mã chung, hoặc server đòi chứng chỉ client"
    } else if has("alert protocol version") || has("unsupported protocol") {
        "server không nhận phiên bản TLS nào đang bật; server cũ thì tắt TLS 1.2 và 1.3 để dùng bản thấp hơn"
    } else if has("alert") && (has("certificate") || has("unknown ca") || has("access denied")) {
        "server không chấp nhận chứng chỉ client"
    } else if has("no application protocol") {
        "server không hỗ trợ phiên bản HTTP đã chọn"
    } else if has("key too small") || has("too weak") || has("legacy sigalg") {
        "server dùng khóa hoặc chữ ký quá yếu; chọn một bộ mã cụ thể nếu vẫn muốn nối"
    } else if has("unsafe legacy renegotiation") {
        "server dùng kiểu TLS cũ không an toàn; chọn một bộ mã cụ thể nếu vẫn muốn nối"
    } else {
        return raw.to_owned();
    };
    format!("{hint} [{raw}]")
}

/// Lỗi TLS xảy ra sau khi bắt tay xong. Với TLS 1.3, server từ chối chứng chỉ client ở lúc này.
pub(crate) fn read_failure(error: &io::Error) -> Option<String> {
    let inner = error.get_ref()?.downcast_ref::<Error>()?;
    let stack = inner.ssl_error()?;
    // Ghi vào ống đã đứt cũng để lại một mục không có câu nào; giữ chỗ cho cảnh báo thật của server.
    let told = stack.errors().iter().any(|error| error.reason().is_some());
    told.then(|| from_stack(stack))
}
