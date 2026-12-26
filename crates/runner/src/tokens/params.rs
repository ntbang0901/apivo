//! Ô nào của phần xác thực được dùng tới. File nhập vào hay mang theo cả ô của những cách khác, và đòi
//! giá trị cho chúng thì chỉ làm phiền người dùng.

use s1post_core::Auth;
use s1post_oauth::{Grant, Jwt, KIND as OAUTH2};

use super::{aws::aws_profile_of, moment::now};

/// Các ô OAuth 2 có mặt trong chính request. Những ô khác chỉ để xin token.
const OAUTH2_SENT: [&str; 3] = ["headerPrefix", "addTokenTo", "tokenType"];
const PASTED: &str = "accessToken";

/// Chỉ nằm trong địa chỉ trang đăng nhập mà trình duyệt mở.
const PAGE: [&str; 3] = ["authUrl", "authRequestParams", "state"];

/// Lấy khóa từ profile thì không đụng tới các ô này.
const AWS_KEYS: [&str; 3] = ["accessKey", "secretKey", "sessionToken"];

/// Token dán sẵn trong file thắng, trừ khi biết chắc nó đã hết hạn.
pub(super) fn usable_paste(auth: &Auth) -> Option<String> {
    let token = auth.text(PASTED)?;
    let expiry = Jwt::decode(&token).and_then(|jwt| jwt.expires_at());
    let is_usable = !token.trim().is_empty() && expiry.is_none_or(|at| at > now());
    is_usable.then_some(token)
}

/// Chỉ có token sau khi một người đăng nhập trên trình duyệt.
pub(crate) fn needs_person(auth: &Auth) -> bool {
    auth.kind == OAUTH2
        && usable_paste(auth).is_none()
        && grant_of(auth).is_some_and(Grant::needs_person)
}

/// Chỉ giữ những ô cần cho việc gửi request, kể cả việc xin token trước khi gửi.
pub(crate) fn keep_used(auth: &mut Auth) {
    if auth.kind == OAUTH2 {
        let is_pasted = usable_paste(auth).is_some();
        let grant = grant_of(auth).filter(|_| !is_pasted);
        auth.params.retain(|name, _| {
            is_sent(name, is_pasted) || grant.is_some_and(|grant| grant.uses(name))
        });
    } else if aws_profile_of(auth).is_some() {
        auth.params
            .retain(|name, _| !AWS_KEYS.contains(&name.as_str()));
    }
}

/// Những ô có mặt trong chính request. `resolved` là phần xác thực này sau khi thay biến.
pub(crate) fn keep_sent(auth: &Auth, resolved: &Auth) -> Auth {
    let mut auth = auth.clone();
    if auth.kind == OAUTH2 {
        let is_pasted = usable_paste(resolved).is_some();
        auth.params.retain(|name, _| is_sent(name, is_pasted));
    } else {
        keep_used(&mut auth);
    }
    auth
}

/// Những ô đi tới nơi cấp token. `resolved` là phần xác thực này sau khi thay biến.
pub(crate) fn keep_login(auth: &Auth, resolved: &Auth) -> Auth {
    let grant = grant_of(resolved).filter(|_| auth.kind == OAUTH2);
    let mut auth = auth.clone();
    auth.params.retain(|name, _| {
        let is_elsewhere = is_sent(name, true) || PAGE.contains(&name.as_str());
        !is_elsewhere && grant.is_some_and(|grant| grant.uses(name))
    });
    auth
}

fn is_sent(name: &str, is_pasted: bool) -> bool {
    OAUTH2_SENT.contains(&name) || name == PASTED && is_pasted
}

fn grant_of(auth: &Auth) -> Option<Grant> {
    Grant::read(auth.text("grant_type")?.trim())
}

/// Phần xác thực không còn token dán sẵn, để dùng cách xin token nằm bên cạnh nó.
pub(crate) fn without_paste(auth: &Auth) -> Auth {
    let mut auth = auth.clone();
    auth.params.remove(PASTED);
    auth
}
