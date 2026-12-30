//! A backup, the loss of the disk, and getting everything back.

use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

use apivo_server::{
    ops::{check, restore, restore::Asked},
    testing::{Person, TestServer},
};
use rusqlite::Connection;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{
    binary::{command, run, text},
    support::{key, push, request_op},
    sync::pull_all,
};

/// Large enough to be kept as a file of its own rather than inside the database.
fn large() -> Vec<u8> {
    (0..200_000u32).flat_map(|n| n.to_le_bytes()).collect()
}

fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

async fn filled(server: &TestServer) -> String {
    let collection = request_op("c1", None, "Bộ sưu tập 🚀");
    let (status, body) = push(server, &server.owner, vec![collection]).await;
    assert_eq!(status, 200, "{body}");
    let ops = vec![request_op("r1", Some("c1"), "Get user")];
    assert_eq!(push(server, &server.owner, ops).await.0, 200);
    let bytes = large();
    let hash = sha(&bytes);
    let path = format!("/api/v1/workspaces/w-1/blobs/{hash}?item=c1");
    let reply = server.owner.send("PUT", &path, bytes).await;
    assert_eq!(reply.status, 200);
    hash
}

/// Rows of the tables that hold what people made.
fn contents(data: &Path) -> Vec<String> {
    let db = Connection::open(data.join("server.db")).unwrap();
    let mut rows = vec![];
    for (table, columns) in [
        ("item", "workspace || id || blob || deleted"),
        ("item_version", "workspace || seq || blob"),
        ("blob", "hash || size || ifnull(hex(data), 'file')"),
        ("account", "id || name || state"),
        ("role_grant", "holder || scope || place || role"),
    ] {
        let sql = format!("SELECT {columns} FROM {table} ORDER BY 1");
        let mut query = db.prepare(&sql).unwrap();
        let found = query.query_map([], |r| r.get::<_, String>(0)).unwrap();
        rows.extend(found.map(|row| format!("{table} {}", row.unwrap())));
    }
    rows
}

async fn names(server: &TestServer, who: &Person) -> Vec<String> {
    let mut names: Vec<String> = pull_all(server, who)
        .await
        .iter()
        .map(|news| {
            news["item"]["content"]["name"]
                .as_str()
                .unwrap_or_default()
                .to_owned()
        })
        .collect();
    names.sort();
    names
}

async fn sign_in(server: &TestServer, who: &Person) -> (u16, Value) {
    let asked = json!({ "login": who.login, "password": who.password, "stay": true });
    server.anonymous().call("POST", "/login", asked).await
}

#[tokio::test(flavor = "multi_thread")]
async fn everything_comes_back_after_the_disk_is_lost() {
    let mut server = TestServer::start().await;
    let hash = filled(&server).await;
    let (pipeline, _) = key(&server.owner, json!({ "acts": "read" })).await;
    let before = contents(server.data());
    let away = tempfile::tempdir().unwrap();
    let file = away.path().join("team.apivobackup");
    let made = server.back_up(&file).unwrap();
    assert!(made.sealed && made.bytes > 0);
    let pin = server.pin.clone();
    let code = server.recovery.clone();
    // Written after the backup, so the backup does not have it.
    let later = vec![request_op("r2", Some("c1"), "Made later")];
    assert_eq!(push(&server, &server.owner, later).await.0, 200);

    // Typed by hand: lowercase, spaces, O for zero.
    let typed = code.to_lowercase().replace('-', " ").replace('0', "o");
    let restored = server
        .lose_and_restore(&file, Some(&typed), false)
        .await
        .unwrap();

    assert_eq!(contents(server.data()), before);
    assert_eq!(
        server.pin, pin,
        "the apps reconnect with the same certificate"
    );
    assert!(restored.new_code.is_none());
    assert_eq!(restored.people, [("an".to_owned(), "An".to_owned())]);
    assert_eq!(restored.keys, [("test key".to_owned(), "An".to_owned())]);
    let bytes = fs::read(server.data().join("blobs").join(&hash[..2]).join(&hash)).unwrap();
    assert_eq!(bytes, large());
    // Sessions end, keys for pipelines keep working.
    assert_eq!(server.owner.get("/me").await.0, 401);
    assert_eq!(pipeline.get("/me").await.0, 200);
    let (status, body) = sign_in(&server, &server.owner).await;
    assert_eq!(status, 200, "{body}");
    let again = server.owner.with(body["token"].as_str().unwrap());
    assert_eq!(names(&server, &again).await, ["Bộ sưu tập 🚀", "Get user"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn revoking_keys_on_restore_stops_the_pipelines_too() {
    let mut server = TestServer::start().await;
    let (pipeline, _) = key(&server.owner, json!({ "acts": "read" })).await;
    let away = tempfile::tempdir().unwrap();
    let file = away.path().join("team.apivobackup");
    server.back_up(&file).unwrap();
    let code = server.recovery.clone();
    let restored = server
        .lose_and_restore(&file, Some(&code), true)
        .await
        .unwrap();
    assert!(restored.keys.is_empty());
    assert_eq!(pipeline.get("/me").await.0, 401);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wrong_code_changes_nothing_and_no_code_still_brings_the_data_back() {
    let mut server = TestServer::start().await;
    filled(&server).await;
    let owner = server.owner.account.clone();
    server
        .write(move |tx| {
            tx.db.execute(
                "INSERT INTO second_factor (account, kind, id, sealed, on_at)
                 VALUES (?1, 'totp', 1, x'00', 1)",
                [&owner],
            )?;
            Ok(())
        })
        .await;
    let before = contents(server.data());
    let away = tempfile::tempdir().unwrap();
    let file = away.path().join("team.apivobackup");
    server.back_up(&file).unwrap();
    let pin = server.pin.clone();

    let empty = tempfile::tempdir().unwrap();
    let target = empty.path().join("data");
    let asked = Asked {
        data: target.clone(),
        file: file.clone(),
        code: Some("AAAA-AAAA-AAAA-AAAA-AAAA-AAAA-AAAA-AAAA".into()),
        revoke_keys: false,
        paused: false,
    };
    let error = restore::restore(&asked, 0).unwrap_err().to_string();
    assert!(error.contains("recovery code"), "{error}");
    assert!(!target.exists());

    let restored = server.lose_and_restore(&file, None, false).await.unwrap();
    assert_eq!(contents(server.data()), before);
    assert_ne!(server.pin, pin);
    let code = restored.new_code.expect("new keys come with a new code");
    assert_ne!(code, server.recovery);
    // Two-factor sign-in was sealed with the lost key, so the password alone gets in.
    let who = server.reconnect(&server.owner);
    let (status, body) = sign_in(&server, &who).await;
    assert_eq!(status, 200, "{body}");
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_secret_can_be_read_out_of_a_backup() {
    let server = TestServer::start().await;
    filled(&server).await;
    let (pipeline, _) = key(&server.owner, json!({ "acts": "read" })).await;
    let away = tempfile::tempdir().unwrap();
    let file = away.path().join("team.apivobackup");
    server.back_up(&file).unwrap();
    let own_key = fs::read(server.data().join("key")).unwrap();
    let tls_key = fs::read(server.data().join("tls/key.pem")).unwrap();
    let hidden: Vec<&[u8]> = vec![
        &own_key,
        // The middle of the PEM: the first line is the same for every key.
        &tls_key[40..90],
        server.owner.token.as_bytes(),
        server.owner.password.as_bytes(),
        pipeline.token.as_bytes(),
        server.recovery.as_bytes(),
    ];
    let mut zip = ZipArchive::new(fs::File::open(&file).unwrap()).unwrap();
    for at in 0..zip.len() {
        let mut entry = zip.by_index(at).unwrap();
        let name = entry.name().unwrap().into_owned();
        let mut bytes = vec![];
        entry.read_to_end(&mut bytes).unwrap();
        assert_ne!(name, "key");
        for secret in &hidden {
            let found = bytes.windows(secret.len()).any(|window| window == *secret);
            assert!(!found, "a secret is readable in {name}");
        }
    }
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn the_backup_file_is_for_its_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let server = TestServer::start().await;
    let away = tempfile::tempdir().unwrap();
    let file = away.path().join("team.apivobackup");
    server.back_up(&file).unwrap();
    assert_eq!(
        fs::metadata(&file).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(files_in(away.path()), ["team.apivobackup"]);
}

fn files_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stored_file_that_is_missing_or_changed_makes_no_backup_at_all() {
    let server = TestServer::start().await;
    let hash = filled(&server).await;
    let stored = server.data().join("blobs").join(&hash[..2]).join(&hash);
    let away = tempfile::tempdir().unwrap();
    let file = away.path().join("team.apivobackup");

    fs::write(&stored, b"rotten").unwrap();
    let error = server.back_up(&file).unwrap_err();
    assert!(
        error.contains("damaged") && error.contains("Shared / c1"),
        "{error}"
    );
    fs::remove_file(&stored).unwrap();
    let error = server.back_up(&file).unwrap_err();
    assert!(
        error.contains("missing") && error.contains("Shared / c1"),
        "{error}"
    );
    assert_eq!(files_in(away.path()), Vec::<String>::new());
}

/// Rewrites a backup, letting `change` alter each entry; `None` leaves it out.
fn rewrite(from: &Path, to: &Path, change: impl Fn(&str, Vec<u8>) -> Option<(String, Vec<u8>)>) {
    let mut zip = ZipArchive::new(fs::File::open(from).unwrap()).unwrap();
    let mut out = ZipWriter::new(fs::File::create(to).unwrap());
    for at in 0..zip.len() {
        let mut entry = zip.by_index(at).unwrap();
        let name = entry.name().unwrap().into_owned();
        let mut bytes = vec![];
        entry.read_to_end(&mut bytes).unwrap();
        if let Some((name, bytes)) = change(&name, bytes) {
            out.start_file(name, SimpleFileOptions::default()).unwrap();
            out.write_all(&bytes).unwrap();
        }
    }
    out.finish().unwrap();
}

fn manifest_with(bytes: &[u8], change: impl Fn(&mut Value)) -> Vec<u8> {
    let mut manifest: Value = serde_json::from_slice(bytes).unwrap();
    change(&mut manifest);
    serde_json::to_vec(&manifest).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_damaged_or_hostile_backup_is_refused_and_leaves_nothing() {
    let server = TestServer::start().await;
    let hash = filled(&server).await;
    let away = tempfile::tempdir().unwrap();
    let good = away.path().join("good.apivobackup");
    server.back_up(&good).unwrap();
    check::check(&good, Some(&server.recovery)).unwrap();
    let blob = format!("blobs/{}/{hash}", &hash[..2]);
    let bad = |name: &str| -> PathBuf { away.path().join(name) };

    let mut bytes = fs::read(&good).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 0xff;
    fs::write(bad("flipped"), &bytes).unwrap();
    bytes.truncate(middle);
    fs::write(bad("cut"), &bytes).unwrap();
    rewrite(&good, &bad("no-blob"), |name, bytes| {
        (name != blob).then(|| (name.into(), bytes))
    });
    // Left out of the list too, so only the database still asks for it.
    rewrite(&good, &bad("unlisted-blob"), |name, bytes| match name {
        name if name == blob => None,
        "manifest.json" => Some((
            name.into(),
            manifest_with(&bytes, |manifest| {
                let files = manifest["files"].as_array_mut().unwrap();
                files.retain(|file| file["name"] != blob.as_str());
            }),
        )),
        _ => Some((name.into(), bytes)),
    });
    for (file, evil) in [("climbing", "../escaped"), ("absolute", "/tmp/escaped")] {
        rewrite(&good, &bad(file), |name, bytes| match name {
            "server.yaml" => Some((evil.into(), bytes)),
            "manifest.json" => Some((
                name.into(),
                manifest_with(&bytes, |manifest| {
                    for listed in manifest["files"].as_array_mut().unwrap() {
                        if listed["name"] == "server.yaml" {
                            listed["name"] = json!(evil);
                        }
                    }
                }),
            )),
            _ => Some((name.into(), bytes)),
        });
    }
    rewrite(&good, &bad("wrong-size"), |name, bytes| match name {
        "manifest.json" => Some((
            name.into(),
            manifest_with(&bytes, |manifest| manifest["files"][0]["size"] = json!(10)),
        )),
        _ => Some((name.into(), bytes)),
    });
    // Far larger once unpacked than the list says.
    rewrite(&good, &bad("swollen"), |name, bytes| match name {
        "server.yaml" => Some((name.into(), vec![0; 50_000_000])),
        _ => Some((name.into(), bytes)),
    });
    rewrite(&good, &bad("newer"), |name, bytes| match name {
        "manifest.json" => Some((
            name.into(),
            manifest_with(&bytes, |manifest| {
                manifest["schema"] = json!(999);
                manifest["version"] = json!("9.0.0");
            }),
        )),
        _ => Some((name.into(), bytes)),
    });

    for name in [
        "flipped",
        "cut",
        "no-blob",
        "unlisted-blob",
        "climbing",
        "absolute",
        "wrong-size",
        "swollen",
        "newer",
    ] {
        let said = check::check(&bad(name), None)
            .map(drop)
            .unwrap_err()
            .to_string();
        let target = tempfile::tempdir().unwrap();
        let data = target.path().join("data");
        let asked = Asked {
            data: data.clone(),
            file: bad(name),
            code: None,
            revoke_keys: false,
            paused: false,
        };
        assert!(restore::restore(&asked, 0).is_err(), "{name} was restored");
        assert!(!data.exists(), "{name} left something behind: {said}");
        if name == "newer" {
            assert!(said.contains("9.0.0"), "{said}");
        }
    }
    assert!(!away.path().join("escaped").exists());
    assert!(!Path::new("/tmp/escaped").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn restore_never_writes_over_a_server_and_can_be_run_again() {
    let server = TestServer::start().await;
    let away = tempfile::tempdir().unwrap();
    let file = away.path().join("team.apivobackup");
    server.back_up(&file).unwrap();
    let ask = |data: &Path| Asked {
        data: data.to_owned(),
        file: file.clone(),
        code: Some(server.recovery.clone()),
        revoke_keys: false,
        paused: false,
    };
    let running = restore::restore(&ask(server.data()), 0)
        .unwrap_err()
        .to_string();
    assert!(running.contains("stop it"), "{running}");

    let target = tempfile::tempdir().unwrap();
    let data = target.path().join("data");
    restore::restore(&ask(&data), 0).unwrap();
    let taken = restore::restore(&ask(&data), 0).unwrap_err().to_string();
    assert!(taken.contains("never overwritten"), "{taken}");

    // Stopped between moving the files in: `server.db` is moved last.
    fs::remove_file(data.join("server.db")).unwrap();
    fs::write(data.join(".restore-unfinished"), "").unwrap();
    fs::create_dir_all(data.join(".apivo-unpack-left")).unwrap();
    restore::restore(&ask(&data), 0).unwrap();
    assert!(data.join("server.db").exists());
    assert!(!data.join(".restore-unfinished").exists());
    assert!(!data.join(".apivo-unpack-left").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_program_backs_up_checks_and_restores() {
    let server = TestServer::start().await;
    filled(&server).await;
    let done = run(server.data(), &["backup"], "");
    let said = text(&done.stdout) + &text(&done.stderr);
    assert!(done.status.success(), "{said}");
    assert!(said.contains("can read the team's collections"), "{said}");
    let folder = server.data().join("backups");
    let file = folder.join(&files_in(&folder)[0]);
    let file = file.to_str().unwrap();

    let args = ["check-backup", file, "--recovery-code-stdin"];
    let done = run(server.data(), &args, &server.recovery);
    let said = text(&done.stdout) + &text(&done.stderr);
    assert!(
        done.status.success() && said.contains("opens its keys"),
        "{said}"
    );

    let target = tempfile::tempdir().unwrap();
    let data = target.path().join("data");
    let done = run(&data, &["restore", file], "");
    let said = text(&done.stdout) + &text(&done.stderr);
    assert!(done.status.success(), "{said}");
    for part in ["an (An)", "New recovery code: ", "apivo://server?at="] {
        assert!(said.contains(part), "{said}");
    }
    let done = run(&data, &["restore", file], "");
    assert_eq!(done.status.code(), Some(1));

    // Under Compose a server started with `run` would have no published port.
    let data = target.path().join("in a container");
    let done = command(&data, &["restore", file])
        .env("APIVO_SERVER_COMPOSE", "server")
        .output()
        .unwrap();
    let said = text(&done.stdout);
    assert!(
        said.contains("Run the server with: docker compose up -d"),
        "{said}"
    );
    let done = command(&data, &["restore", file])
        .env("APIVO_SERVER_COMPOSE", "server")
        .output()
        .unwrap();
    let said = text(&done.stderr);
    assert!(
        !done.status.success() && said.contains("docker compose down -v"),
        "{said}"
    );
    assert!(!said.contains("mv "), "{said}");
}

#[tokio::test(flavor = "multi_thread")]
async fn files_named_in_the_settings_but_not_on_this_machine_are_asked_for() {
    let server = TestServer::start().await;
    fs::write(
        server.data().join("server.yaml"),
        "address: https://team.example.com\ntls: files\ncertificate: /gone/cert.pem\n\
         key: /gone/key.pem\nmail:\n  host: smtp.example.com\n  from: no-reply@example.com\n  \
         user: team\n  passwordFile: /gone/mail\n",
    )
    .unwrap();
    let away = tempfile::tempdir().unwrap();
    let file = away.path().join("team.apivobackup");
    server.back_up(&file).unwrap();
    let data = away.path().join("data");
    let done = run(&data, &["restore", file.to_str().unwrap()], "");
    let said = text(&done.stdout) + &text(&done.stderr);
    assert!(done.status.success(), "{said}");
    for part in [
        "/gone/cert.pem",
        "/gone/key.pem",
        "/gone/mail",
        "New recovery code: ",
        "Address: https://team.example.com",
        " invite",
    ] {
        assert!(said.contains(part), "no {part}: {said}");
    }
    assert!(data.join("server.db").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_certificate_made_after_the_recovery_code_does_not_keep_the_server_down() {
    let mut server = TestServer::start().await;
    server.stop().await;
    fs::remove_dir_all(server.data().join("tls")).unwrap();
    server.restart().await;
    let away = tempfile::tempdir().unwrap();
    let file = away.path().join("team.apivobackup");
    server.back_up(&file).unwrap();
    let code = server.recovery.clone();
    let restored = server
        .lose_and_restore(&file, Some(&code), false)
        .await
        .unwrap();
    assert!(restored.new_certificate && restored.new_code.is_none());
    let who = server.reconnect(&server.owner);
    assert_eq!(sign_in(&server, &who).await.0, 200);

    // The code now holds the key of the new certificate.
    let pin = server.pin.clone();
    server.back_up(&file).unwrap();
    let restored = server
        .lose_and_restore(&file, Some(&code), false)
        .await
        .unwrap();
    assert!(!restored.new_certificate);
    assert_eq!(server.pin, pin);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_with_other_files_is_left_as_it_was() {
    let server = TestServer::start().await;
    let target = tempfile::tempdir().unwrap();
    let file = target.path().join("team.apivobackup");
    server.back_up(&file).unwrap();
    fs::write(target.path().join("notes.txt"), "mine").unwrap();
    let args = ["restore", file.to_str().unwrap()];
    let done = run(target.path(), &args, "");
    assert!(!done.status.success());
    let said = text(&done.stderr);
    assert!(said.contains("already contains notes.txt"), "{said}");
    assert_eq!(files_in(target.path()), ["notes.txt", "team.apivobackup"]);

    // The backup itself may lie in the folder it is restored into.
    fs::remove_file(target.path().join("notes.txt")).unwrap();
    let done = run(target.path(), &args, "");
    assert!(done.status.success(), "{}", text(&done.stderr));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_backup_sent_elsewhere_leaves_nothing_here_and_counts_once_it_arrived() {
    let server = TestServer::start().await;
    let left = server.data().join("backup-left");
    let args = ["backup", "--to", "-"];

    // Whoever was to take it hung up.
    let mut gone = command(server.data(), &args)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    drop(gone.stdout.take());
    assert!(!gone.wait().unwrap().success());
    assert!(!left.exists(), "nothing has left");
    assert!(files_in(&server.data().join("backups")).is_empty());

    let done = run(server.data(), &args, "");
    assert!(done.status.success(), "{}", text(&done.stderr));
    let away = tempfile::tempdir().unwrap();
    let file = away.path().join("got.apivobackup");
    fs::write(&file, &done.stdout).unwrap();
    check::check(&file, Some(&server.recovery)).unwrap();
    assert!(left.exists());
    assert!(files_in(&server.data().join("backups")).is_empty());
}
