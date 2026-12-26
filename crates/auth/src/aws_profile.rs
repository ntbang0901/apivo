use std::{fmt, path::Path};

use crate::{
    AuthError,
    aws_files::{AwsFiles, Section},
    aws_sso::AwsSso,
};

/// Khóa AWS lấy từ một thư mục kiểu `~/.aws`.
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

/// Một profile có khóa bằng cách nào.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AwsLogin {
    /// Khóa ghi sẵn trong file.
    Keys(AwsProfile),
    /// Phải đăng nhập AWS IAM Identity Center rồi đổi lấy khóa tạm.
    Sso(AwsSso),
}

/// Một dòng để chọn profile. Không kèm khóa nào.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AwsProfileInfo {
    pub name: String,
    pub region: Option<String>,
    pub needs_login: bool,
    /// Vì sao profile này không dùng được.
    pub problem: Option<String>,
}

/// Cách lấy khóa phải chạy lệnh ngoài hoặc gọi dịch vụ khác.
const UNSUPPORTED: [&str; 3] = [
    "credential_process",
    "web_identity_token_file",
    "login_session",
];

pub fn load_aws_profile(directory: &Path, profile: &str) -> Result<AwsLogin, AuthError> {
    let profile = match profile.trim() {
        "" => "default",
        name => name,
    };
    login(&AwsFiles::read(directory)?, profile)
}

pub fn list_aws_profiles(directory: &Path) -> Result<Vec<AwsProfileInfo>, AuthError> {
    let files = AwsFiles::read(directory)?;
    let info = |name: &str| {
        let login = login(&files, name);
        AwsProfileInfo {
            name: name.to_owned(),
            region: get(&files.profile(name), "region"),
            needs_login: matches!(login, Ok(AwsLogin::Sso(_))),
            problem: login.err().map(|error| error.to_string()),
        }
    };
    Ok(files.names().into_iter().map(info).collect())
}

fn login(files: &AwsFiles, profile: &str) -> Result<AwsLogin, AuthError> {
    let sections = files.profile(profile);
    if sections.is_empty() {
        return Err(AuthError::Invalid(format!(
            "không có profile AWS \"{profile}\"; đang có: {}",
            files.names().join(", ")
        )));
    }
    let unsupported = |key: &str| {
        AuthError::Invalid(format!(
            "profile AWS \"{profile}\" lấy khóa bằng {key}, cách này chưa hỗ trợ"
        ))
    };
    // AWS CLI ưu tiên role hơn khóa ghi sẵn, nên dùng khóa đó sẽ sai quyền mà không báo gì.
    if get(&sections, "role_arn").is_some() {
        return Err(unsupported("role_arn"));
    }
    // AWS CLI cũng để SSO thắng khóa ghi sẵn.
    if let Some(sso) = AwsSso::read(files, profile, &sections)? {
        return Ok(AwsLogin::Sso(sso));
    }
    // Hai khóa phải lấy từ cùng một nơi, nếu không sẽ ghép khóa của hai tài khoản.
    let keys = sections.iter().find_map(|section| {
        let access_key = section.get("aws_access_key_id")?.to_string();
        let secret_key = section.get("aws_secret_access_key")?.to_string();
        Some((access_key, secret_key, section.get("aws_session_token")))
    });
    let Some((access_key, secret_key, session_token)) = keys else {
        let known = |key: &&str| get(&sections, key).is_some();
        return Err(match UNSUPPORTED.into_iter().find(known) {
            Some(key) => unsupported(key),
            None => AuthError::Invalid(format!(
                "profile AWS \"{profile}\" không có đủ aws_access_key_id và aws_secret_access_key"
            )),
        });
    };
    Ok(AwsLogin::Keys(AwsProfile {
        access_key,
        secret_key,
        session_token: session_token.map(str::to_string),
        region: get(&sections, "region"),
    }))
}

pub(crate) fn get(sections: &[&Section], key: &str) -> Option<String> {
    let found = sections.iter().find_map(|section| section.get(key));
    found.map(str::to_string)
}
