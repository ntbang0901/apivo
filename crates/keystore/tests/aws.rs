mod support;

use std::{fs, time::Duration};

use s1post_keystore::{Kind, Place, Step, TroubleKind};
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};
use support::{Memory, keeper, keeper_at, store};

const HOUR: Duration = Duration::from_secs(3600);

fn place(text: &str) -> Place {
    Place::read(Kind::Aws, text).unwrap()
}

fn config(server: &Server, extra: Value) -> Value {
    let mut config = json!({
        "kind": "aws", "region": "ap-southeast-1", "endpoint": server.url("/"),
        "keys": { "source": "typed", "accessKeyId": "AKTEST" },
    });
    let fields = extra.as_object().unwrap().clone();
    config.as_object_mut().unwrap().extend(fields);
    config
}

fn keys() -> Value {
    json!({ "secretAccessKey": "test-secret-key" })
}

fn sts(action: &str, key: &str) -> Reply {
    Reply::new(200).header("Content-Type", "text/xml").body(format!(
        "<{action}Response><{action}Result><Credentials><AccessKeyId>{key}</AccessKeyId>\
         <SecretAccessKey>temp-{key}</SecretAccessKey><SessionToken>tok-{key}</SessionToken>\
         <Expiration>2099-01-01T00:00:00Z</Expiration></Credentials></{action}Result></{action}Response>"
    ))
}

fn secret(text: &str) -> Reply {
    Reply::json(&json!({ "Name": "app/prod", "SecretString": text }))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_secret_is_asked_with_a_signature_in_the_region_of_its_arn() {
    let server = Server::start();
    server.reply("/", secret(r#"{"user":"an","password":"aws-password"}"#));
    let keeper = keeper();
    let sessions = Memory::default();
    let store = store(config(&server, json!({})), keys());
    let arn = "arn:aws:secretsmanager:eu-west-1:1:secret:app-AbC?version=AWSPREVIOUS#password";
    let found = keeper
        .read(&store, &place(arn), HOUR, &sessions)
        .await
        .unwrap();
    assert_eq!(found.value, "aws-password");
    let sent = &server.requests()[0];
    assert_eq!(
        sent.header("x-amz-target"),
        Some("secretsmanager.GetSecretValue")
    );
    let signed = sent.header("authorization").unwrap();
    assert!(signed.contains("Credential=AKTEST/"), "{signed}");
    assert!(
        signed.contains("/eu-west-1/secretsmanager/aws4_request"),
        "{signed}"
    );
    let body: Value = serde_json::from_slice(&sent.body).unwrap();
    assert_eq!(body["VersionStage"], "AWSPREVIOUS");
    assert!(
        !sessions.log().contains("aws-password") && !sessions.log().contains("test-secret-key")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn parameters_and_binary_secrets_are_read_and_errors_are_explained() {
    let server = Server::start();
    let keeper = keeper();
    let sessions = Memory::default();
    server.reply(
        "/",
        Reply::json(&json!({ "Parameter": { "Value": "tham số 🔑" } })),
    );
    server.reply("/", Reply::json(&json!({ "SecretBinary": "Y2jhu68=" })));
    server.reply("/", Reply::json(&json!({ "SecretBinary": "//8=" })));
    let refused =
        |kind: &str| Reply::new(400).body(json!({ "__type": kind, "message": "no" }).to_string());
    server.reply("/", refused("ResourceNotFoundException"));
    server.reply("/", refused("com.amazonaws#AccessDeniedException"));
    server.reply("/", refused("UnrecognizedClientException"));
    server.reply("/", refused("InvalidSignatureException"));
    let store = store(config(&server, json!({})), keys());
    let read = async |text: &str| {
        let found = keeper
            .read(&store, &place(text), Duration::ZERO, &sessions)
            .await;
        found
            .map(|found| found.value)
            .map_err(|trouble| trouble.message)
    };
    assert_eq!(read("ssm:/app/khóa?version=3").await.unwrap(), "tham số 🔑");
    let body: Value = serde_json::from_slice(&server.requests()[0].body).unwrap();
    assert_eq!(
        body,
        json!({ "Name": "/app/khóa:3", "WithDecryption": true })
    );
    assert_eq!(read("binary").await.unwrap(), "chữ");
    assert!(read("binary").await.unwrap_err().contains("binary data"));
    assert!(
        read("a")
            .await
            .unwrap_err()
            .contains("region ap-southeast-1")
    );
    assert!(
        read("a")
            .await
            .unwrap_err()
            .contains("secretsmanager:GetSecretValue")
    );
    assert!(
        read("a")
            .await
            .unwrap_err()
            .contains("wrong or has expired")
    );
    assert!(read("a").await.unwrap_err().contains("clock is off"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_code_is_asked_once_then_the_role_is_assumed() {
    let server = Server::start();
    server.reply("/", sts("GetSessionToken", "ASIAMFA"));
    server.reply("/", sts("AssumeRole", "ASIAROLE"));
    server.reply("/", secret("the-value"));
    let keeper = keeper();
    let sessions = Memory::default();
    let store = store(
        config(
            &server,
            json!({ "mfaSerial": "arn:aws:iam::1:mfa/an", "roleArn": "arn:aws:iam::2:role/reader" }),
        ),
        keys(),
    );
    assert_eq!(keeper.step(&store), Some(Step::Code));
    let at = place("app/prod");
    let need = keeper
        .read(&store, &at, HOUR, &sessions)
        .await
        .err()
        .unwrap();
    assert_eq!(need.kind, TroubleKind::Code);
    assert!(keeper.enter(&store, "12", &sessions).await.is_err());
    keeper.enter(&store, " 123456 ", &sessions).await.unwrap();
    assert_eq!(
        keeper
            .read(&store, &at, HOUR, &sessions)
            .await
            .unwrap()
            .value,
        "the-value"
    );
    let sent = server.requests();
    let asked: Vec<String> = sent.iter().map(|one| one.text()).collect();
    assert!(asked[0].contains("Action=GetSessionToken") && asked[0].contains("TokenCode=123456"));
    assert!(asked[1].contains("Action=AssumeRole") && asked[1].contains("DurationSeconds=3600"));
    assert_eq!(sent[1].header("x-amz-security-token"), Some("tok-ASIAMFA"));
    assert_eq!(sent[2].header("x-amz-security-token"), Some("tok-ASIAROLE"));
    assert_eq!(sessions.whats().len(), 3, "{:?}", sessions.whats());
    assert!(!sessions.log().contains("123456"), "{}", sessions.log());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_profile_gives_the_keys_at_the_time_they_are_needed() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("credentials"),
        "[company]\naws_access_key_id = AKPROFILE\naws_secret_access_key = test-key\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("config"),
        "[profile company]\nregion = eu-central-1\n",
    )
    .unwrap();
    let server = Server::start();
    server.reply("/", secret("the-value"));
    let keeper = keeper_at(None, Some(dir.path().to_owned()), vec![]);
    let sessions = Memory::default();
    let config = json!({
        "kind": "aws", "endpoint": server.url("/"),
        "keys": { "source": "profile", "profile": "company" },
    });
    let store = store(config, json!({}));
    keeper
        .read(&store, &place("a"), HOUR, &sessions)
        .await
        .unwrap();
    let signed = server.requests()[0]
        .header("authorization")
        .unwrap()
        .to_owned();
    assert!(
        signed.contains("AKPROFILE/") && signed.contains("/eu-central-1/"),
        "{signed}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_sso_profile_signs_in_with_a_device_code_then_reads() {
    let server = Server::start();
    let dir = tempfile::tempdir().unwrap();
    let config = format!(
        "[profile company]\nsso_start_url = https://d-1.awsapps.com/start\nsso_region = us-east-1\n\
         sso_account_id = 123\nsso_role_name = reader\nregion = eu-west-1\nendpoint_url = {}\n",
        server.url("")
    );
    fs::write(dir.path().join("config"), config).unwrap();
    server.reply(
        "/client/register",
        Reply::json(&json!({ "clientId": "machine", "clientSecret": "machine-secret" })),
    );
    server.reply(
        "/device_authorization",
        Reply::json(&json!({
            "deviceCode": "hidden-code", "userCode": "ABCD-EFGH", "verificationUri": "https://d.example/",
            "verificationUriComplete": "https://d.example/?user_code=ABCD-EFGH",
            "expiresIn": 600, "interval": 1,
        })),
    );
    server.reply(
        "/token",
        Reply::new(400).body(r#"{"error":"authorization_pending"}"#),
    );
    server.reply(
        "/token",
        Reply::json(
            &json!({ "accessToken": "sso-session", "refreshToken": "renew-token", "expiresIn": 3600 }),
        ),
    );
    server.reply(
        "/federation/credentials",
        Reply::json(&json!({ "roleCredentials": {
            "accessKeyId": "ASIASSO", "secretAccessKey": "temp-key", "sessionToken": "tok-temp",
            "expiration": 4_000_000_000_000_i64,
        } })),
    );
    server.reply("/", secret("sso-value"));
    let keeper = keeper_at(None, Some(dir.path().to_owned()), vec![]);
    let sessions = Memory::default();
    let config = json!({
        "kind": "aws", "endpoint": server.url("/"),
        "keys": { "source": "profile", "profile": "company" },
    });
    let store = store(config, json!({}));
    assert_eq!(keeper.step(&store), Some(Step::Device));
    let need = keeper
        .read(&store, &place("a"), HOUR, &sessions)
        .await
        .err()
        .unwrap();
    assert_eq!(need.kind, TroubleKind::SignIn);

    let device = keeper.begin_device(&store, &sessions).await.unwrap();
    assert_eq!(device.code, "ABCD-EFGH");
    assert_eq!(
        keeper
            .poll_device(&store, &device, &sessions)
            .await
            .unwrap(),
        Some(1)
    );
    assert_eq!(
        keeper
            .poll_device(&store, &device, &sessions)
            .await
            .unwrap(),
        None
    );
    let found = keeper
        .read(&store, &place("a"), HOUR, &sessions)
        .await
        .unwrap();
    assert_eq!(found.value, "sso-value");
    let last = server.requests().pop().unwrap();
    assert_eq!(last.header("x-amz-security-token"), Some("tok-temp"));
    let log = sessions.log();
    for secret in ["sso-session", "machine-secret", "hidden-code", "temp-key"] {
        assert!(!log.contains(secret), "{log}");
    }
}
