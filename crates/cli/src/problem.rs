//! Câu báo lỗi cho người đọc.

use std::io;

use anyhow::Error;
use s1post_runner::{MASK, Redactor};

/// Nối các nguyên nhân thành một câu, mỗi điều chỉ nói một lần.
///
/// Lỗi hay chép lại thứ người dùng vừa gõ nên phải che bí mật.
pub fn explain(error: &Error) -> String {
    let mut said = String::new();
    for cause in error.chain() {
        let (english, text) = if let Some(error) = cause.downcast_ref::<io::Error>() {
            (error.to_string(), reason(error))
        } else if let Some(error) = cause.downcast_ref::<serde_json::Error>() {
            let place = format!("sai ở dòng {}, cột {}", error.line(), error.column());
            (error.to_string(), place)
        } else {
            (String::new(), cause.to_string())
        };
        if !english.is_empty() {
            said = said.replace(&english, &text);
        }
        if !said.contains(&text) {
            let gap = if said.is_empty() { "" } else { ": " };
            said += &format!("{gap}{text}");
        }
    }
    hide(&said)
}

/// Che những gì trông như bí mật, dùng khi chưa có hoặc không còn bộ che của lần chạy.
pub fn hide(text: &str) -> String {
    Redactor::new().text(text).into_owned()
}

/// Chép lại thứ vừa gõ sai, trừ khi nó trông như một khóa gõ nhầm chỗ.
pub fn typed(text: &str) -> &str {
    if Redactor::looks_like_key(text) {
        MASK
    } else {
        text
    }
}

pub fn reason(error: &io::Error) -> String {
    use io::ErrorKind as Kind;
    let text = match error.kind() {
        Kind::NotFound => "không có file này",
        Kind::PermissionDenied => "không có quyền",
        Kind::IsADirectory => "đây là thư mục",
        Kind::NotADirectory => "đường dẫn đi qua một file, không phải thư mục",
        Kind::ReadOnlyFilesystem => "ổ đĩa chỉ cho đọc",
        Kind::StorageFull => "ổ đĩa đầy",
        Kind::ConnectionRefused => "máy đó từ chối kết nối",
        Kind::ConnectionReset => "kết nối bị ngắt",
        Kind::TimedOut => "không trả lời",
        _ => return error.to_string(),
    };
    text.to_owned()
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, anyhow};

    use super::*;

    #[test]
    fn each_reason_is_said_once_in_vietnamese() {
        let missing = io::Error::from_raw_os_error(2);
        let copied = format!("không đọc được a: {missing}");
        let error = Err::<(), _>(missing).context(copied).unwrap_err();
        assert_eq!(explain(&error), "không đọc được a: không có file này");

        let broken = serde_json::from_str::<i32>("[").unwrap_err();
        let error = Err::<(), _>(broken).context("a.json").unwrap_err();
        assert_eq!(explain(&error), "a.json: sai ở dòng 1, cột 0");
        assert_eq!(explain(&anyhow!("x").context("y")), "y: x");
    }

    #[test]
    fn what_the_user_typed_is_not_repeated_when_secret() {
        let error = anyhow!("không đọc được http://an:pw@h/c.json?apikey=abc");
        assert_eq!(
            explain(&error),
            "không đọc được http://an:****@h/c.json?apikey=****"
        );
    }
}
