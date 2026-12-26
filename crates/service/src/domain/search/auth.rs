//! Ô nào của phần xác thực có chữ do người dùng gõ, và ô nào phải che.

/// Tham số chọn từ danh sách có sẵn. Người dùng không gõ chữ vào đó nên cũng không tìm hay thay.
const CHOICES: [&str; 5] = ["in", "addTokenTo", "signatureMethod", "algorithm", "alg"];

/// Những ô phải gõ chữ của từng kiểu xác thực, như trong khung soạn.
const PARAMS: [(&str, &[&str]); 12] = [
    ("bearer", &["token"]),
    ("basic", &["username", "password"]),
    ("apikey", &["key", "value"]),
    ("oauth2", &["accessToken", "headerPrefix"]),
    (
        "oauth1",
        &[
            "consumerKey",
            "consumerSecret",
            "privateKey",
            "token",
            "tokenSecret",
            "callback",
            "verifier",
            "timestamp",
            "nonce",
            "version",
            "realm",
        ],
    ),
    (
        "jwt",
        &[
            "secret",
            "privateKey",
            "payload",
            "headerPrefix",
            "queryParamKey",
            "header",
        ],
    ),
    (
        "digest",
        &[
            "username",
            "password",
            "realm",
            "nonce",
            "qop",
            "nonceCount",
            "clientNonce",
            "opaque",
        ],
    ),
    (
        "awsv4",
        &[
            "accessKey",
            "secretKey",
            "region",
            "service",
            "sessionToken",
        ],
    ),
    (
        "hawk",
        &[
            "authId",
            "authKey",
            "user",
            "nonce",
            "timestamp",
            "extraData",
            "app",
            "delegation",
        ],
    ),
    ("ntlm", &["username", "password", "domain", "workstation"]),
    (
        "edgegrid",
        &[
            "accessToken",
            "clientToken",
            "clientSecret",
            "baseURL",
            "headersToSign",
            "maxBodySize",
            "nonce",
            "timestamp",
        ],
    ),
    (
        "asap",
        &["iss", "aud", "kid", "privateKey", "sub", "claims", "exp"],
    ),
];

/// Đổi kiểu xác thực thì ô của kiểu trước vẫn nằm lại trong file mà không hiện ra ở đâu nữa. Ô lạ thì
/// không chắc là của kiểu nào nên vẫn tìm.
fn is_left_over(kind: &str, name: &str) -> bool {
    let is_known = PARAMS.iter().any(|(own, _)| *own == kind);
    let mut owners = PARAMS.iter().filter(|(_, names)| names.contains(&name));
    is_known && owners.clone().next().is_some() && owners.all(|(own, _)| *own != kind)
}

/// Ô đang hiện trong khung soạn và gõ chữ vào được.
pub(super) fn is_typed(kind: &str, name: &str) -> bool {
    !CHOICES.contains(&name) && !is_left_over(kind, name)
}

pub(super) fn is_secret(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let endings = ["token", "secret", "password", "key", "assertion", "code"];
    // Tên của khóa trong API key và trong Hawk, EdgeGrid là phần công khai.
    let public = ["key", "accesskey", "consumerkey", "queryparamkey"].contains(&name.as_str());
    // `value` là khóa của kiểu API key, và kiểu lạ cũng hay dùng tên này.
    name == "value" || (!public && endings.iter().any(|ending| name.ends_with(ending)))
}
