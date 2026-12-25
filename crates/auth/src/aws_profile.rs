use std::{fmt, path::Path};

use crate::AuthError;

/// Lấy khóa AWS từ một thư mục kiểu `~/.aws` (file `credentials` và `config`).
#[derive(Clone, PartialEq, Eq)]
pub struct AwsProfile {
    pub access_key: String,
    pub secret_key: String,
    pub session_token: Option<String>,
    pub region: Option<String>,
}

/// Che secret key và session token. Access key không phải bí mật và giúp biết đang dùng khóa nào.
impl fmt::Debug for AwsProfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AwsProfile")
            .field("access_key", &self.access_key)
            .field("secret_key", &"***")
            .field("session_token", &self.session_token.as_ref().map(|_| "***"))
            .field("region", &self.region)
            .finish()
    }
}

struct Section {
    name: String,
    /// Tên viết thường.
    values: Vec<(String, String)>,
}

impl Section {
    fn get(&self, key: &str) -> Option<&str> {
        let found = self.values.iter().rfind(|(known, _)| known == key);
        found
            .map(|(_, value)| value.as_str())
            .filter(|value| !value.is_empty())
    }
}

/// Cách lấy khóa phải gọi mạng, chạy lệnh ngoài hoặc mở trình duyệt.
const INDIRECT: [&str; 6] = [
    "sso_session",
    "sso_start_url",
    "sso_account_id",
    "credential_process",
    "web_identity_token_file",
    "login_session",
];

pub fn load_aws_profile(directory: &Path, profile: &str) -> Result<AwsProfile, AuthError> {
    let profile = match profile.trim() {
        "" => "default",
        name => name,
    };
    let credentials = read(directory, "credentials", |name| Some(name.to_string()))?;
    let config = read(directory, "config", |name| {
        match name.split_once(char::is_whitespace) {
            Some(("profile", name)) => Some(name.trim().trim_matches(['"', '\'']).to_string()),
            // Trong file config chỉ `default` được viết không có chữ `profile`.
            _ => (name == "default").then(|| name.to_string()),
        }
    })?;
    if credentials.is_none() && config.is_none() {
        return Err(AuthError::Invalid(format!(
            "không có file credentials hay config trong {}",
            directory.display()
        )));
    }
    let all: Vec<Section> = credentials.into_iter().chain(config).flatten().collect();
    let sections: Vec<&Section> = all.iter().filter(|s| s.name == profile).collect();
    if sections.is_empty() {
        let mut names: Vec<&str> = all.iter().map(|s| s.name.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        return Err(AuthError::Invalid(format!(
            "không có profile AWS \"{profile}\"; đang có: {}",
            names.join(", ")
        )));
    }
    let get = |key: &str| sections.iter().find_map(|section| section.get(key));
    let unsupported = |key: &str| {
        AuthError::Invalid(format!(
            "profile AWS \"{profile}\" lấy khóa bằng {key}, cách này chưa hỗ trợ"
        ))
    };
    // AWS CLI ưu tiên role hơn khóa ghi sẵn, nên dùng khóa đó sẽ sai quyền mà không báo gì.
    if get("role_arn").is_some() {
        return Err(unsupported("role_arn"));
    }
    // Hai khóa phải lấy từ cùng một nơi, nếu không sẽ ghép khóa của hai tài khoản.
    let keys = sections.iter().find_map(|section| {
        let access_key = section.get("aws_access_key_id")?.to_string();
        let secret_key = section.get("aws_secret_access_key")?.to_string();
        Some((access_key, secret_key, section.get("aws_session_token")))
    });
    let Some((access_key, secret_key, session_token)) = keys else {
        return Err(match INDIRECT.into_iter().find(|key| get(key).is_some()) {
            Some(key) => unsupported(key),
            None => AuthError::Invalid(format!(
                "profile AWS \"{profile}\" không có đủ aws_access_key_id và aws_secret_access_key"
            )),
        });
    };
    Ok(AwsProfile {
        access_key,
        secret_key,
        session_token: session_token.map(str::to_string),
        region: get("region").map(str::to_string),
    })
}

/// `None` khi không có file. `name` đổi tên trong ngoặc vuông thành tên profile, `None` thì bỏ qua.
fn read(
    directory: &Path,
    file: &str,
    name: impl Fn(&str) -> Option<String>,
) -> Result<Option<Vec<Section>>, AuthError> {
    let path = directory.join(file);
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(AuthError::Invalid(format!(
                "không đọc được {}: {error}",
                path.display()
            )));
        }
    };
    let text = String::from_utf8_lossy(&bytes);
    Ok(Some(parse(text.trim_start_matches('\u{feff}'), name)))
}

fn parse(text: &str, name: impl Fn(&str) -> Option<String>) -> Vec<Section> {
    let mut sections: Vec<Section> = vec![];
    let mut skipping = true;
    let mut nested = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with(['#', ';']) {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix('[') {
            let inside = rest.split(']').next().unwrap_or(rest).trim();
            let found = name(inside);
            skipping = found.is_none();
            nested = false;
            sections.extend(found.map(|name| Section {
                name,
                values: vec![],
            }));
            continue;
        }
        let (Some((key, value)), Some(section), false) =
            (trimmed.split_once('='), sections.last_mut(), skipping)
        else {
            continue;
        };
        // Dòng thụt vào sau `s3 =` là cài đặt con của s3, không phải của profile.
        if nested && line.starts_with([' ', '\t']) {
            continue;
        }
        let value = without_comment(value).trim().to_string();
        nested = value.is_empty();
        section.values.push((key.trim().to_lowercase(), value));
    }
    sections
}

/// Chú thích cuối dòng phải có khoảng trắng đứng trước, vì secret key có thể chứa `#`.
fn without_comment(value: &str) -> &str {
    let mut after_space = false;
    for (at, letter) in value.char_indices() {
        if after_space && matches!(letter, '#' | ';') {
            return &value[..at];
        }
        after_space = letter.is_whitespace();
    }
    value
}
