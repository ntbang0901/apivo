use std::{
    fs,
    path::{Path, PathBuf},
};

use s1post_auth::{AwsProfile, load_aws_profile};

/// Thư mục kiểu `~/.aws`, tự xóa khi xong.
struct Home(PathBuf);

impl Home {
    fn new(name: &str, credentials: Option<&str>, config: Option<&str>) -> Self {
        let path =
            std::env::temp_dir().join(format!("s1post-auth-aws-{name}-{}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        for (file, text) in [("credentials", credentials), ("config", config)] {
            if let Some(text) = text {
                fs::write(path.join(file), text).unwrap();
            }
        }
        Self(path)
    }

    fn load(&self, profile: &str) -> Result<AwsProfile, String> {
        load_aws_profile(&self.0, profile).map_err(|error| error.to_string())
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn keys(access: &str, secret: &str, token: Option<&str>, region: Option<&str>) -> AwsProfile {
    AwsProfile {
        access_key: access.into(),
        secret_key: secret.into(),
        session_token: token.map(str::to_string),
        region: region.map(str::to_string),
    }
}

#[test]
fn joins_credentials_with_region_from_config() {
    let home = Home::new(
        "join",
        Some(
            "\u{feff}# ghi chú\n[default]\naws_access_key_id = AK1\n\taws_secret_access_key=s/1+=#x\n\n\
             ; ghi chú\r\n[ work ]\r\nAWS_ACCESS_KEY_ID=AK2 # khóa cũ\r\naws_secret_access_key = s2 ; hết\r\n\
             aws_session_token = t2==\r\n",
        ),
        Some(
            "[default]\nregion = us-east-1\n[profile work]\nregion=ap-southeast-1\n\
             s3 =\n    region = nested\n    max_concurrent_requests = 20\noutput = json\n\
             [work]\nregion = ignored\n[sso-session work]\nregion = ignored\n",
        ),
    );
    let first = keys("AK1", "s/1+=#x", None, Some("us-east-1"));
    assert_eq!(home.load("default").unwrap(), first);
    assert_eq!(home.load("").unwrap(), first);
    let work = keys("AK2", "s2", Some("t2=="), Some("ap-southeast-1"));
    assert_eq!(home.load("work").unwrap(), work);
}

#[test]
fn reads_keys_from_config_alone() {
    let config = "[profile \"my team\"]\naws_access_key_id=A\naws_secret_access_key=B\n";
    let home = Home::new("config", None, Some(config));
    assert_eq!(home.load("my team").unwrap(), keys("A", "B", None, None));
}

#[test]
fn never_mixes_keys_of_two_files() {
    let home = Home::new(
        "mix",
        Some("[default]\naws_access_key_id=HALF\n"),
        Some("[default]\naws_access_key_id=A\naws_secret_access_key=B\n"),
    );
    assert_eq!(home.load("default").unwrap(), keys("A", "B", None, None));
}

#[test]
fn explains_what_is_wrong() {
    let home = Home::new(
        "errors",
        Some("[base]\naws_access_key_id=A\naws_secret_access_key=B\n[half]\naws_access_key_id=A\n"),
        Some(
            "[profile only-region]\nregion=eu-west-1\n\
             [profile role]\nrole_arn=arn:aws:iam::1:role/x\nsource_profile=base\n\
             aws_access_key_id=A\naws_secret_access_key=B\n\
             [profile sso]\nsso_session=corp\nsso_account_id=1\n\
             [profile tool]\ncredential_process=/bin/x --secret hunter2\n",
        ),
    );
    for (profile, expected) in [
        ("only-region", "không có đủ aws_access_key_id"),
        ("half", "không có đủ aws_access_key_id"),
        ("role", "role_arn, cách này chưa hỗ trợ"),
        ("sso", "sso_session, cách này chưa hỗ trợ"),
        ("tool", "credential_process, cách này chưa hỗ trợ"),
        ("nope", "đang có: base, half, only-region, role, sso, tool"),
    ] {
        let error = home.load(profile).unwrap_err();
        assert!(
            error.contains(expected) && error.contains(profile),
            "{error}"
        );
        assert!(!error.contains("hunter2"));
    }
    let error = load_aws_profile(Path::new("/khong/co"), "default")
        .unwrap_err()
        .to_string();
    assert!(error.contains("/khong/co"), "{error}");
}

#[test]
fn debug_hides_secrets() {
    let shown = format!(
        "{:?}",
        keys("AKIA1", "secret-key", Some("session-token"), None)
    );
    assert!(shown.contains("AKIA1"));
    assert!(
        !shown.contains("secret-key") && !shown.contains("session-token"),
        "{shown}"
    );
}
