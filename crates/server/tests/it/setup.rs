//! Setting up the data folder and what the command line says.

use std::{fs, path::Path};

use apivo_server::{
    command,
    config::{Config, TlsMode},
    testing::fingerprint_of,
    tls,
};

use crate::binary::{command, run, serve, set_up, text};

const PASSWORD: &str = "a sentence long enough to test";

/// Runs `setup` with extra flags; returns whether it succeeded and what it printed.
fn setup(data: &Path, flags: &[&str]) -> (bool, String) {
    let args = [&["setup", "--login", "an", "--password-stdin"], flags].concat();
    let done = run(data, &args, PASSWORD);
    (
        done.status.success(),
        text(&done.stdout) + &text(&done.stderr),
    )
}

fn pair(dir: &Path) {
    tls::ensure_own(dir).unwrap();
}

#[test]
fn a_wrong_certificate_is_named_and_leaves_nothing_behind() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let (one, two) = (dir.path().join("one"), dir.path().join("two"));
    pair(&one);
    pair(&two);
    let certificate = tls::own_files(&one).0;
    let certificate = certificate.to_str().unwrap();
    let missing = dir.path().join("missing.pem");
    let flags = ["--tls", "files", "--certificate", certificate, "--key"];
    let (done, said) = setup(&data, &[&flags[..], &[missing.to_str().unwrap()]].concat());
    assert!(!done && said.contains("missing.pem"), "{said}");
    assert!(!data.exists());
    // The key of another certificate.
    let other = tls::own_files(&two).1;
    let (done, _) = setup(&data, &[&flags[..], &[other.to_str().unwrap()]].concat());
    assert!(!done && !data.exists());

    let key = tls::own_files(&one).1;
    let (done, said) = setup(&data, &[&flags[..], &[key.to_str().unwrap()]].concat());
    assert!(done, "{said}");
}

#[test]
fn certificate_paths_do_not_depend_on_where_the_server_is_started() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    pair(dir.path());
    let args = "setup --login an --password-stdin --tls files --certificate tls/cert.pem --key tls/key.pem";
    let typed = dir.path().join("typed");
    fs::write(&typed, PASSWORD).unwrap();
    let done = command(&data, &args.split(' ').collect::<Vec<_>>())
        .current_dir(dir.path())
        .stdin(fs::File::open(typed).unwrap())
        .output()
        .unwrap();
    assert!(done.status.success(), "{}", text(&done.stderr));
    let config = Config::load(&data).unwrap();
    assert_eq!(config.tls, TlsMode::Files);
    assert!(config.certificate.unwrap().is_absolute());
    assert!(config.key.unwrap().is_absolute());
}

#[test]
fn a_folder_with_other_things_in_it_is_not_taken_over() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("ảnh cưới.txt"), "").unwrap();
    let (done, said) = setup(dir.path(), &[]);
    assert!(!done && said.contains("ảnh cưới.txt"), "{said}");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);

    // A newly mounted disk, or a setup interrupted earlier, can still be used.
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("lost+found")).unwrap();
    fs::write(dir.path().join(".DS_Store"), "").unwrap();
    fs::write(dir.path().join("server.db"), "").unwrap();
    fs::write(dir.path().join("server.db-wal"), "").unwrap();
    for draft in [
        "status.json.new",
        "key.sealed.new",
        "backup-record.json.new",
    ] {
        fs::write(dir.path().join(draft), "").unwrap();
    }
    let (done, said) = setup(dir.path(), &[]);
    assert!(done, "{said}");
}

/// Everything setup and the server write, short of the owner: what a setup cut off halfway leaves.
#[tokio::test(flavor = "multi_thread")]
async fn a_setup_that_was_cut_off_can_be_run_again() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let address = set_up(&data, PASSWORD);
    drop(serve(&data, address, std::process::Stdio::null()).await);
    fs::remove_file(data.join("server.db")).unwrap();
    for tail in ["-wal", "-shm"] {
        let _ = fs::remove_file(data.join(format!("server.db{tail}")));
    }
    let (done, said) = setup(&data, &[]);
    assert!(done, "{said}");
}

#[test]
fn data_that_cannot_be_read_is_not_called_unprepared() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("server.db"),
        "this is not a store".repeat(100),
    )
    .unwrap();
    assert!(command::is_set_up(dir.path()).is_err());
    let done = run(dir.path(), &["serve"], "");
    let said = text(&done.stderr);
    assert!(said.contains("could not open"), "{said}");
}

#[test]
fn blank_names_fall_back_to_the_usual_ones() {
    let dir = tempfile::tempdir().unwrap();
    let (done, said) = setup(dir.path(), &["--name", " ", "--team", ""]);
    assert!(done, "{said}");
    let db = rusqlite::Connection::open(dir.path().join("server.db")).unwrap();
    let names: (String, String) = db
        .query_row("SELECT a.name, t.name FROM account a, team t", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    assert_eq!(names, ("an".into(), "Team".into()));
}

#[test]
fn the_next_command_names_the_folder_unless_it_is_the_usual_one() {
    let dir = tempfile::tempdir().unwrap();
    let (done, said) = setup(&dir.path().join("a"), &[]);
    assert!(done && said.ends_with("apivo-server serve\n"), "{said}");
    let data = dir.path().join("b c");
    let (done, said) = setup(&dir.path().join("a"), &["--data", data.to_str().unwrap()]);
    let next = format!("apivo-server serve --data \"{}\"\n", data.display());
    assert!(done && said.ends_with(&next), "{said}");
}

#[test]
fn the_invite_follows_the_address_in_the_settings() {
    let dir = tempfile::tempdir().unwrap();
    set_up(dir.path(), PASSWORD);
    fs::write(
        dir.path().join("server.yaml"),
        "address: https://team.test:8443/\n",
    )
    .unwrap();
    let said = text(&run(dir.path(), &["doors"], "").stdout);
    let pin = fingerprint_of(dir.path());
    let link = format!("apivo://server?at=https://team.test:8443&cert={pin}");
    assert!(said.contains(&link), "{said}");
}

#[test]
fn a_proxy_that_was_not_named_is_pointed_out() {
    let dir = tempfile::tempdir().unwrap();
    let (done, said) = setup(&dir.path().join("a"), &["--tls", "proxy"]);
    assert!(
        done && said.contains("trustedProxies: [127.0.0.1]"),
        "{said}"
    );
    let named = ["--tls", "proxy", "--trusted-proxy", "127.0.0.1"];
    let (done, said) = setup(&dir.path().join("b"), &named);
    assert!(done && !said.contains("trustedProxies"), "{said}");
}

#[test]
fn help_speaks_one_language() {
    let dir = tempfile::tempdir().unwrap();
    for args in [
        &["--help"][..],
        &["setup", "--help"],
        &["serve", "--help"],
        &["doors", "--help"],
        &["reset-password", "--help"],
        &["invite", "--help"],
        &["health", "--help"],
        &["member", "--help"],
        &["member", "add", "--help"],
        &["member", "list", "--help"],
        &["member", "role", "--help"],
        &["member", "off", "--help"],
        &["member", "on", "--help"],
    ] {
        let said = text(&run(dir.path(), args, "").stdout);
        assert!(said.contains("Usage:"), "{args:?}: {said}");
        assert!(said.is_ascii(), "{args:?}: {said}");
    }
    let said = text(&run(dir.path(), &["doors"], "").stdout);
    assert!(said.contains("needs permission to edit"), "{said}");
}
