//! Những cách xác thực của s1post mà Postman không có.

use s1post_core::Auth;

use crate::KIND;

/// Vì sao phần xác thực này xuất sang Postman thì không chạy được. `None` khi Postman hiểu nó.
pub fn missing_in_postman(auth: &Auth) -> Option<&'static str> {
    let is = |name: &str, value: &str| auth.text(name).as_deref() == Some(value);
    match auth.kind.as_str() {
        "loginRequest" => Some(
            "Postman không có kiểu lấy token từ request đăng nhập. Hãy thay bằng script chạy trước request, \
             hoặc một kiểu OAuth 2.0",
        ),
        KIND if is("grant_type", "device_code") => {
            Some("Postman không có cách lấy token bằng mã thiết bị. Hãy chọn cách lấy khác")
        }
        "awsv4"
            if auth
                .text("profile")
                .is_some_and(|name| !name.trim().is_empty()) =>
        {
            Some("Postman không đọc được khóa từ profile AWS trên máy. Hãy điền khóa vào biến")
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_our_own_ways_are_named() {
        let device = Auth::new(KIND).with("grant_type", "device_code");
        let profile = Auth::new("awsv4").with("profile", "công ty");
        for auth in [Auth::new("loginRequest"), device, profile] {
            assert!(missing_in_postman(&auth).is_some(), "{auth:?}");
        }
        let password = Auth::new(KIND).with("grant_type", "password_credentials");
        for auth in [
            Auth::new("bearer"),
            password,
            Auth::new("awsv4").with("profile", ""),
        ] {
            assert_eq!(missing_in_postman(&auth), None);
        }
    }
}
