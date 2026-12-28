//! 1Password and external commands, with fake programs.

mod support;

use std::{fs, os::unix::fs::PermissionsExt, path::Path, time::Duration};

use s1post_keystore::{Environment, Keeper, Kind, Place, TroubleKind};
use serde_json::{Value, json};
use support::{Memory, keeper_at, store};

const HOUR: Duration = Duration::from_secs(3600);

fn script(dir: &Path, name: &str, body: &str) {
    let path = dir.join(name);
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
}

async fn read(
    keeper: &Keeper,
    config: Value,
    credentials: Value,
    kind: Kind,
    place: &str,
) -> Result<String, String> {
    let store = store(config, credentials);
    let place = Place::read(kind, place).unwrap();
    let found = keeper.read(&store, &place, HOUR, &Memory::default()).await;
    found
        .map(|found| found.value)
        .map_err(|trouble| trouble.message)
}

#[tokio::test(flavor = "multi_thread")]
async fn one_password_reads_an_address_with_or_without_a_service_account() {
    let dir = tempfile::tempdir().unwrap();
    script(
        dir.path(),
        "op",
        r#"printf '%s|' "$@"; printf '%s%s' "$OP_SERVICE_ACCOUNT_TOKEN" "$OP_CONNECT_HOST""#,
    );
    let keeper = keeper_at(None, None, vec![dir.path().to_owned()]);
    let app = json!({ "kind": "onePassword", "account": "company.1password.com" });
    let got = read(
        &keeper,
        app,
        json!({}),
        Kind::OnePassword,
        "op://Kho/Mục $(id)/mật khẩu",
    )
    .await;
    assert_eq!(
        got.unwrap(),
        "read|--no-newline|op://Kho/Mục $(id)/mật khẩu|--account=company.1password.com|"
    );
    keeper.forget(None);
    let service = json!({ "kind": "onePassword", "signIn": "serviceAccount" });
    let token = json!({ "serviceAccountToken": "ops-test" });
    let got = read(&keeper, service, token, Kind::OnePassword, "op://a/b/c").await;
    assert_eq!(got.unwrap(), "read|--no-newline|op://a/b/c|ops-test");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_missing_or_unconfigured_op_says_what_to_do() {
    let dir = tempfile::tempdir().unwrap();
    let keeper = keeper_at(None, None, vec![dir.path().to_owned()]);
    let config = json!({ "kind": "onePassword" });
    let missing = read(
        &keeper,
        config.clone(),
        json!({}),
        Kind::OnePassword,
        "op://a/b/c",
    )
    .await;
    assert!(missing.unwrap_err().contains("brew install 1password-cli"));
    script(
        dir.path(),
        "op",
        r#"echo '[ERROR] 2027/01/01 No accounts configured for use with 1Password CLI.' >&2; exit 1"#,
    );
    let unset = read(
        &keeper,
        config.clone(),
        json!({}),
        Kind::OnePassword,
        "op://a/b/c",
    )
    .await;
    assert!(unset.unwrap_err().contains("Integrate with 1Password CLI"));
    let wrong = read(&keeper, config, json!({}), Kind::OnePassword, "a/b/c").await;
    assert!(wrong.unwrap_err().contains("op://"));
}

#[tokio::test(flavor = "multi_thread")]
async fn browsing_one_password_keeps_names_and_addresses_only() {
    let dir = tempfile::tempdir().unwrap();
    script(
        dir.path(),
        "op",
        r#"case "$1 $2" in
'vault list') echo '[{"id":"v1","name":"Company"}]' ;;
'item list') echo '[{"id":"i1","title":"Stripe"}]' ;;
'item get') echo '{"fields":[{"label":"password","value":"must-not-leak","reference":"op://Company/Stripe/password"},{"label":"notes"}]}' ;;
esac"#,
    );
    let keeper = keeper_at(None, None, vec![dir.path().to_owned()]);
    let sessions = Memory::default();
    let store = store(json!({ "kind": "onePassword" }), json!({}));
    let browse = async |at: &str| {
        keeper
            .browse(&store, at, None, "", &sessions)
            .await
            .unwrap()
    };
    assert_eq!(browse("").await.entries[0].place, "vault:v1");
    assert_eq!(browse("vault:v1").await.entries[0].place, "item:v1:i1");
    let fields = browse("item:v1:i1").await;
    assert_eq!(fields.entries.len(), 1);
    assert_eq!(fields.entries[0].place, "op://Company/Stripe/password");
    assert!(!format!("{fields:?}{}", sessions.log()).contains("must-not-leak"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_command_gets_the_name_as_one_argument_without_a_shell() {
    let dir = tempfile::tempdir().unwrap();
    script(dir.path(), "store", r#"printf '%s\n' "$#:$2""#);
    let keeper = keeper_at(None, None, vec![dir.path().to_owned()]);
    let config = json!({ "kind": "command", "line": "store get 'tiền tố {name}' -w" });
    let name = "có dấu cách $(id) ; `ls` #?";
    let got = read(&keeper, config.clone(), json!({}), Kind::Command, name).await;
    assert_eq!(got.unwrap(), format!("3:tiền tố {name}"));
    let flag = read(&keeper, config, json!({}), Kind::Command, "--config=x").await;
    assert!(flag.unwrap_err().contains("start with -"));

    script(dir.path(), "json", r#"echo '{"value":"from-json"}'"#);
    let config = json!({ "kind": "command", "line": "json {name}", "field": "value" });
    let got = read(&keeper, config, json!({}), Kind::Command, "a").await;
    assert_eq!(got.unwrap(), "from-json");

    script(dir.path(), "broken", r#"echo "not found $1" >&2; exit 3"#);
    let config = json!({ "kind": "command", "line": "broken {name}" });
    let got = read(&keeper, config, json!({}), Kind::Command, "abc").await;
    assert_eq!(
        got.unwrap_err(),
        "the command exited with code 3: not found abc"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cancelled_read_kills_the_program_and_endless_output_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let mark = dir.path().join("still-alive");
    script(
        dir.path(),
        "slow",
        &format!("sleep 1; touch '{}'", mark.display()),
    );
    let keeper = keeper_at(
        None,
        None,
        vec![dir.path().to_owned(), "/bin".into(), "/usr/bin".into()],
    );
    let config = json!({ "kind": "command", "line": "slow {name}" });
    let slow = read(&keeper, config, json!({}), Kind::Command, "a");
    assert!(
        tokio::time::timeout(Duration::from_millis(300), slow)
            .await
            .is_err()
    );
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(!mark.exists());

    script(dir.path(), "endless", "exec yes");
    let config = json!({ "kind": "command", "line": "endless {name}" });
    let got = read(&keeper, config, json!({}), Kind::Command, "a").await;
    let error = got.expect_err("a truncated value must not be sent");
    assert!(error.contains("more than 1 MB"), "{error}");
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_run_where_programs_are_not_allowed() {
    let keeper = Keeper::new(Environment {
        client: s1post_http::Client::new(Default::default()).unwrap(),
        home: None,
        aws: None,
        search_path: std::sync::Arc::new(|_| vec![]),
        processes: false,
    });
    let config = json!({ "kind": "command", "line": "echo {name}" });
    let got = read(&keeper, config, json!({}), Kind::Command, "a").await;
    assert!(got.unwrap_err().contains("is not allowed to run programs"));
    let store = store(json!({ "kind": "onePassword" }), json!({}));
    let refused = keeper
        .check(&store, &Memory::default())
        .await
        .err()
        .unwrap();
    assert_eq!(refused.kind, TroubleKind::Other);
}
