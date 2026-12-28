use std::{
    fs,
    path::{Path, PathBuf},
};

use s1post_auth::{AwsLogin, AwsProfile, AwsSso, list_aws_profiles, load_aws_profile};

/// A folder like `~/.aws`, deleted when done.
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
        match load_aws_profile(&self.0, profile).map_err(|error| error.to_string())? {
            AwsLogin::Keys(keys) => Ok(keys),
            AwsLogin::Sso(sso) => panic!("{sso:?}"),
        }
    }

    fn sso(&self, profile: &str) -> AwsSso {
        match load_aws_profile(&self.0, profile).unwrap() {
            AwsLogin::Sso(sso) => sso,
            AwsLogin::Keys(keys) => panic!("{keys:?}"),
        }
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
        ("only-region", "is missing aws_access_key_id"),
        ("half", "is missing aws_access_key_id"),
        ("role", "role_arn, which is not supported yet"),
        ("sso", "has no [sso-session corp] section"),
        ("tool", "credential_process, which is not supported yet"),
        (
            "nope",
            "available: base, half, only-region, role, sso, tool",
        ),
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
fn an_sso_profile_says_where_to_log_in() {
    let config = "[profile mới]\nsso_session = công ty\nsso_account_id = 123\nsso_role_name = Đọc\nregion = ap-southeast-1\n\
                  [sso-session công ty]\nsso_start_url = https://d-1.awsapps.com/start\nsso_region = us-east-1\n\
                  [profile cũ]\nsso_start_url = https://d-2.awsapps.com/start\nsso_region = eu-west-1\nsso_account_id = 9\n\
                  sso_role_name = Quản trị\nendpoint_url = http://localhost:4566\naws_access_key_id = A\naws_secret_access_key = B\n\
                  [profile thiếu]\nsso_session = công ty\nsso_account_id = 123\n";
    let home = Home::new("sso", None, Some(config));
    let new = home.sso("mới");
    assert_eq!(new.session.as_deref(), Some("công ty"));
    assert_eq!(new.start_url, "https://d-1.awsapps.com/start");
    assert_eq!(
        (&*new.sso_region, new.region.as_deref()),
        ("us-east-1", Some("ap-southeast-1"))
    );
    assert_eq!((&*new.account, &*new.role), ("123", "Đọc"));
    let old = home.sso("cũ");
    assert_eq!(
        (old.session, old.endpoint.as_deref()),
        (None, Some("http://localhost:4566"))
    );
    let error = home.load("thiếu").unwrap_err();
    assert!(error.contains("has no sso_role_name"), "{error}");
}

#[test]
fn a_session_of_the_aws_cli_is_shared() {
    let config = "[profile a]\nsso_start_url = https://d-2.awsapps.com/start\nsso_region = x\nsso_account_id = 9\nsso_role_name = r\n";
    let home = Home::new("cache", None, Some(config));
    let sso = home.sso("a");
    assert_eq!(sso.cli_session(&home.0), None);
    let cache = home.0.join("sso/cache");
    fs::create_dir_all(&cache).unwrap();
    // SHA-1 of the start URL, computed with `shasum`.
    let file = cache.join("1d47cd59199f5382ea3263cd651594c6f924286d.json");
    let save = |text: &str| fs::write(&file, text).unwrap();
    save(
        r#"{"startUrl": "https://d-2.awsapps.com/start/", "accessToken": "t", "expiresAt": "2030-01-01T00:00:00Z"}"#,
    );
    assert_eq!(
        sso.cli_session(&home.0),
        Some(("t".into(), "2030-01-01T00:00:00Z".into()))
    );
    save(
        r#"{"startUrl": "https://khac.awsapps.com/start", "accessToken": "t", "expiresAt": "2030-01-01T00:00:00Z"}"#,
    );
    assert_eq!(sso.cli_session(&home.0), None);
    save("không phải JSON");
    assert_eq!(sso.cli_session(&home.0), None);
}

#[test]
fn lists_every_profile_without_any_key() {
    let home = Home::new(
        "list",
        Some("[default]\naws_access_key_id=A\naws_secret_access_key=B\n"),
        Some(
            "[default]\nregion=us-east-1\n[profile role]\nrole_arn=x\n[profile sso]\nsso_start_url=https://a.vn\nsso_region=r\nsso_account_id=1\nsso_role_name=x\n[sso-session không phải profile]\n",
        ),
    );
    let listed = list_aws_profiles(&home.0).unwrap();
    let names: Vec<_> = listed
        .iter()
        .map(|one| (&*one.name, one.needs_login, one.problem.is_some()))
        .collect();
    assert_eq!(
        names,
        [
            ("default", false, false),
            ("role", false, true),
            ("sso", true, false)
        ]
    );
    assert_eq!(listed[0].region.as_deref(), Some("us-east-1"));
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
