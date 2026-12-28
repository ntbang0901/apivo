//! The vault used from the command line. Values are never printed, never plain on disk, and only reach
//! the hosts an item allows.

mod support;

use std::{fs, path::Path, sync::Arc};

use s1post_local::{DATABASE, Db, FileKey};
use serde_json::{Value, json};
use support::{Place, Ran, get};

const VALUE: &str = "gia-tri-thu-cua-ket-9";
const PASSWORD: &str = "mật khẩu két";

fn vault(place: &Place, args: &[&str], stdin: &str) -> Ran {
    let data = place.path("data");
    let mut command = place.command(args);
    command.env("S1POST_DATA", data);
    support::feed(command, stdin.as_bytes())
}

fn run(place: &Place, more: &[&str], password: Option<&str>) -> Ran {
    let mut command = place.command(&["run", "c.json", "--verbose", "--report", "json=r.json"]);
    command.args(more).env("S1POST_DATA", place.path("data"));
    if let Some(password) = password {
        command.env("S1POST_VAULT_PASSWORD", password);
    }
    command.output().unwrap().into()
}

fn add(place: &Place, name: &str, more: &[&str]) -> String {
    let args: Vec<_> = ["secret", "create", name]
        .into_iter()
        .chain(more.iter().copied())
        .collect();
    let ran = vault(place, &args, &format!("{VALUE}\n")).exits(0);
    ran.out.trim().to_owned()
}

fn db(place: &Place) -> Db {
    let dir = place.path("data");
    Db::open_beside(&dir.join(DATABASE), Arc::new(FileKey(dir.join("key")))).unwrap()
}

fn lock(place: &Place) {
    let db = db(place);
    let key = db.vault_key().unwrap().unwrap();
    db.set_vault_password(&key, PASSWORD, None).unwrap();
}

fn sends(header: &str, test: &str) -> Value {
    let mut item = get("A", "/a", test);
    item["request"]["header"] = json!([{"key": "x-khoa", "value": header}]);
    item
}

fn header(place: &Place) -> Option<String> {
    let requests = place.server.requests();
    Some(requests.first()?.header("x-khoa")?.to_owned())
}

fn assert_nowhere(dir: &Path, text: &str) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            assert_nowhere(&path, text);
        } else {
            let bytes = fs::read(&path).unwrap();
            let is_in = bytes.windows(text.len()).any(|at| at == text.as_bytes());
            assert!(!is_in, "{} holds the value", path.display());
        }
    }
}

#[test]
fn creating_prints_only_the_id_and_listing_never_prints_the_value() {
    let place = Place::new();
    let flags = ["--domain", "https://API.vi-du.vn/v1", "--note", "của đội"];
    let ran = vault(
        &place,
        &[&["secret", "create", " Khóa A "], &flags[..]].concat(),
        &format!("{VALUE}\r\n"),
    )
    .exits(0);
    let id = ran.out.trim().to_owned();
    assert!(id.chars().all(|letter| letter.is_ascii_hexdigit()) && id.len() == 24);
    assert!(ran.err.contains("{{vault:Khóa A}}"), "{}", ran.err);

    let table = vault(&place, &["secret", "list"], "").exits(0);
    for part in ["Khóa A", "api.vi-du.vn", "ready", &id] {
        assert!(table.out.contains(part), "{}", table.out);
    }
    let json = vault(&place, &["secret", "list", "--json"], "").exits(0);
    assert_eq!(json.json()[0]["id"], id.as_str());
    assert_eq!(json.json()[0]["note"], "của đội");
    for said in [ran, table, json] {
        assert!(!(said.out + &said.err).contains(VALUE));
    }
    assert_nowhere(place.dir.path(), VALUE);

    let db = db(&place);
    let key = db.vault_key().unwrap().unwrap();
    assert_eq!(db.vault_value(&key, &id).unwrap().as_deref(), Some(VALUE));
}

#[test]
fn an_item_that_cannot_be_saved_is_refused_with_a_reason() {
    let place = Place::new();
    let empty = vault(&place, &["secret", "list"], "").exits(0);
    assert!(empty.err.contains("The vault is empty"));
    assert!(
        !place.path("data").exists(),
        "viewing must not create a vault"
    );

    add(&place, "Khóa", &[]);
    for (args, stdin, reason) in [
        (
            &["Khóa"][..],
            VALUE,
            "the vault already has an item named \"Khóa\"",
        ),
        (&["a{b"], VALUE, "braces"),
        (&["  "], VALUE, "cannot be empty"),
        (&["b", "--domain", "a b"], VALUE, "is not a host name"),
        (&["b"], "\n", "stdin is empty"),
    ] {
        let ran = vault(&place, &[&["secret", "create"], args].concat(), stdin).exits(2);
        assert!(ran.err.contains(reason), "{}", ran.err);
        assert!(!ran.err.contains(VALUE));
    }
}

#[test]
fn a_run_takes_values_from_the_vault_and_hides_them() {
    let place = Place::new();
    add(&place, "Khóa", &["--domain", "127.0.0.1"]);
    place.collection(json!([sends(
        "{{vault: Khóa }}",
        "console.log(pm.request.headers.get('x-khoa')); pm.test('xong', () => {});"
    )]));
    let ran = run(&place, &[], None).exits(0);
    assert_eq!(header(&place).as_deref(), Some(VALUE));
    let shown = ran.out + &ran.err + &place.read("r.json");
    assert!(!shown.contains(VALUE), "{shown}");
}

#[test]
fn a_value_does_not_reach_a_host_outside_its_list() {
    let place = Place::new();
    add(&place, "Khóa", &["--domain", "api.vi-du.vn"]);
    place.collection(json!([sends("{{vault:Khóa}}", "")]));
    let ran = run(&place, &[], None).exits(1);
    assert_eq!(header(&place), None);
    assert!(
        ran.out.contains("Khóa") && ran.out.contains("127.0.0.1"),
        "{}",
        ran.out
    );
}

#[test]
fn scripts_need_a_flag_to_use_the_vault() {
    let place = Place::new();
    add(&place, "Khóa", &[]);
    let script = "const value = await pm.vault.get('Khóa');
        pm.test('đúng', () => pm.expect(value).to.equal('gia-tri-thu-' + 'cua-ket-9'));
        await pm.vault.set('Mới', 'gia-tri-moi-1'); await pm.vault.unset('Khóa');";
    place.collection(json!([sends("a", script)]));
    let ran = run(&place, &[], None).exits(1);
    assert!(ran.out.contains("--allow-vault-scripts"), "{}", ran.out);

    run(&place, &["--allow-vault-scripts"], None).exits(0);
    let names: Vec<_> = db(&place).vault_items().unwrap();
    let names: Vec<_> = names.iter().map(|item| item.name.as_str()).collect();
    assert_eq!(names, ["Mới"]);
    assert_nowhere(&place.path("data"), "gia-tri-moi-1");
    assert!(!place.read("r.json").contains("gia-tri-moi-1"));
}

#[test]
fn a_locked_vault_needs_its_password() {
    let place = Place::new();
    add(&place, "Khóa", &[]);
    lock(&place);
    let two = [
        sends("{{vault:Khóa}}", ""),
        sends("{{vault:Khóa}}", "pm.test('xong', () => {});"),
    ];
    place.collection(json!(two));

    let ran = run(&place, &[], None).exits(1);
    assert!(ran.out.contains("S1POST_VAULT_PASSWORD"), "{}", ran.out);
    let ran = run(&place, &[], Some("sai rồi")).exits(1);
    assert!(ran.out.contains("does not unlock the vault"), "{}", ran.out);
    assert!(place.server.requests().is_empty());

    // The vault password must not travel into the collection through other environment variables.
    place.collection(json!([
        sends("{{vault:Khóa}}", ""),
        sends("{{env:S1POST_VAULT_PASSWORD}}", "")
    ]));
    run(&place, &["--system-env"], Some(PASSWORD)).exits(0);
    assert_eq!(header(&place).as_deref(), Some(VALUE));
    let last = place.server.requests().pop().unwrap();
    assert_eq!(last.header("x-khoa"), Some("{{env:S1POST_VAULT_PASSWORD}}"));
}

#[test]
fn a_machine_without_a_vault_only_hears_that_the_item_is_missing() {
    let place = Place::new();
    place.collection(json!([sends("{{vault:Khóa}}", "")]));
    let ran = run(&place, &[], None).exits(0);
    assert!(ran.out.contains("no usable vault item"), "{}", ran.out);
    assert!(!place.path("data").exists());
}
