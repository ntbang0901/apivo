//! AWS keys from local profiles, counted by the requests the server receives. Never touches the real `~/.aws`.

mod support;

use std::{fs, path::PathBuf, sync::Arc};

use s1post_model::Collection;
use s1post_runner::{AwsSource, Event, ItemOutcome, Listener, Runner, RunnerConfig};
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};
use support::{Ran, collection, config, get, options, run_with};
use tempfile::TempDir;

struct Silent;

impl Listener for Silent {
    fn on(&self, _: &Event) {}
}

const PORTAL: &str = "https://d-1.awsapps.com/start";
/// SHA-1 of the name `công ty`, the file name the AWS CLI uses.
const CACHE: &str = "sso/cache/2a8dec0c6fe4c91bc289018fea9c99ffdeb4593f.json";

fn home(server: &Server) -> TempDir {
    let home = tempfile::tempdir().unwrap();
    let text = format!(
        "[sso-session công ty]\nsso_start_url = {PORTAL}\nsso_region = us-east-1\n\
         [profile sso]\nsso_session = công ty\nsso_account_id = 123\nsso_role_name = Đọc\n\
         region = ap-southeast-1\nendpoint_url = {}\n\
         [default]\naws_access_key_id = AKDEFAULT\naws_secret_access_key = s\nregion = eu-west-1\n",
        server.url("")
    );
    fs::write(home.path().join("config"), text).unwrap();
    home
}

fn log_in_with_cli(home: &TempDir, token: &str, until: &str) {
    let path = home.path().join(CACHE);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let saved = json!({ "startUrl": PORTAL, "accessToken": token, "expiresAt": until });
    fs::write(path, saved.to_string()).unwrap();
}

fn with_aws(home: &TempDir) -> RunnerConfig {
    RunnerConfig {
        aws: Some(AwsSource {
            directory: PathBuf::from(home.path()),
            profile: None,
        }),
        ..config()
    }
}

fn signed_by(profile: &str) -> Value {
    let mut item = get("A", "/a");
    item["request"]["auth"] = json!({ "type": "awsv4", "awsv4": [
        { "key": "profile", "value": profile }, { "key": "service", "value": "execute-api" },
        // Left over from typing by hand.
        { "key": "accessKey", "value": "AKCŨ" }, { "key": "sessionToken", "value": "cũ" },
    ] });
    item
}

fn keys(id: &str) -> Reply {
    Reply::json(&json!({ "roleCredentials": {
        "accessKeyId": id, "secretAccessKey": "bi-mat-tam", "sessionToken": "phien-tam",
        "expiration": 4_000_000_000_000_i64,
    } }))
}

fn reason(ran: &Ran) -> String {
    match &ran.reports().last().unwrap().outcome {
        ItemOutcome::NotSent(reason) => reason.clone(),
        other => panic!("{other:?}"),
    }
}

const CREDENTIALS: &str = "/federation/credentials?role_name=%C4%90%E1%BB%8Dc&account_id=123";

#[tokio::test]
async fn a_request_names_its_own_profile() {
    let server = Server::start();
    let home = home(&server);
    // An empty name means the default profile, not leftover hand-typed keys.
    for name in ["default", " "] {
        let all = collection(&[signed_by(name)]);
        run_with(with_aws(&home), all, options(&server)).await;
        let sent = server.requests().pop().unwrap();
        let header = sent.header("authorization").unwrap();
        assert!(header.contains("Credential=AKDEFAULT/"), "{header}");
        assert!(header.contains("/eu-west-1/execute-api/"), "{header}");
        assert_eq!(sent.header("x-amz-security-token"), None);
    }
}

#[tokio::test]
async fn the_session_of_the_cli_gives_keys_once_for_many_requests() {
    let server = Server::start();
    server.reply(CREDENTIALS, keys("ASIATAM"));
    let home = home(&server);
    log_in_with_cli(&home, "phien-cua-cli", "2090-01-01T00:00:00Z");
    let runner = Runner::new(with_aws(&home)).unwrap();
    let all = collection(&[signed_by("sso")]);
    let all = Collection::from_value(&all).unwrap();
    let runs = (0..20).map(|_| {
        let (runner, all, options) = (runner.clone(), all.clone(), options(&server));
        tokio::spawn(async move { runner.run(&all, options, Arc::new(Silent)).await.unwrap() })
    });
    for run in runs.collect::<Vec<_>>() {
        run.await.unwrap();
    }
    let requests = server.requests();
    let asked: Vec<_> = requests
        .iter()
        .filter(|it| it.target() == CREDENTIALS)
        .collect();
    assert_eq!(asked.len(), 1);
    assert_eq!(
        asked[0].header("x-amz-sso_bearer_token"),
        Some("phien-cua-cli")
    );
    let sent: Vec<_> = requests.iter().filter(|it| it.target() == "/a").collect();
    assert_eq!(sent.len(), 20);
    for request in sent {
        assert_eq!(request.header("x-amz-security-token"), Some("phien-tam"));
        let header = request.header("authorization").unwrap();
        assert!(header.contains("Credential=ASIATAM/"), "{header}");
        assert!(header.contains("/ap-southeast-1/"), "{header}");
    }
}

#[tokio::test]
async fn without_a_live_session_it_asks_for_a_login() {
    let server = Server::start();
    let home = home(&server);
    log_in_with_cli(&home, "cu", "2020-01-01T00:00:00Z");
    let ran = run_with(
        with_aws(&home),
        collection(&[signed_by("sso")]),
        options(&server),
    )
    .await;
    let why = reason(&ran);
    assert!(
        why.starts_with("sign-in required: not signed in to AWS for profile \"sso\""),
        "{why}"
    );
    assert_eq!(server.trail(), "");

    // AWS revoked the session although the file still calls it valid.
    log_in_with_cli(&home, "bi-thu-hoi", "2090-01-01T00:00:00Z");
    server.reply(
        CREDENTIALS,
        Reply::json(&json!({ "message": "x" })).status(401),
    );
    let ran = run_with(
        with_aws(&home),
        collection(&[signed_by("sso")]),
        options(&server),
    )
    .await;
    assert!(
        reason(&ran).starts_with("sign-in required"),
        "{}",
        reason(&ran)
    );

    server.reply(
        CREDENTIALS,
        Reply::json(&json!({ "message": "No access" })).status(403),
    );
    let ran = run_with(
        with_aws(&home),
        collection(&[signed_by("sso")]),
        options(&server),
    )
    .await;
    let why = reason(&ran);
    assert!(
        why.contains("does not allow using this role: No access"),
        "{why}"
    );
}

#[tokio::test]
async fn a_preview_never_talks_to_aws() {
    let server = Server::start();
    let home = home(&server);
    log_in_with_cli(&home, "phien-cua-cli", "2090-01-01T00:00:00Z");
    let mut options = options(&server);
    options.preview = true;
    let ran = run_with(with_aws(&home), collection(&[signed_by("sso")]), options).await;
    assert_eq!(server.trail(), "");
    assert!(matches!(
        ran.reports()[0].outcome,
        ItemOutcome::Preview { .. }
    ));
}
