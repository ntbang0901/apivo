//! Vault-using scripts on a command-line-only machine: no dialog can ask, so permission is given by command.

mod support;

use std::fs;

use support::monitors::{command, workspace};

const SCRIPT: &str =
    "pm.request.headers.add({ key: 'X-Ma', value: await pm.vault.get('ma-kho') });";

#[test]
fn a_script_is_read_before_it_may_use_the_vault_from_the_terminal() {
    let place = workspace();
    let dir = place.path("kho/collections/kho");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("collection.yaml"), "id: c2\nname: Kho\n").unwrap();
    let request = format!(
        "id: k1\nname: Hỏi kho\norder: 1\nmethod: GET\nurl: '{}'\nscripts:\n  beforeRequest: \"{SCRIPT}\"\n",
        place.server.url("/kho")
    );
    fs::write(dir.join("hoi.yaml"), request).unwrap();
    place
        .s1post_reading(&["secret", "create", "ma-kho"], b"gia-tri-thu-4821")
        .exits(0);
    let vault = |more: &[&str]| {
        let mut args = vec!["vault", "Kho"];
        args.extend(more);
        command(&place, &args)
    };

    let blocked = command(&place, &["create", "--collection", "c2"]).exits(1);
    assert!(blocked.out.contains("--allow-scripts"), "{}", blocked.out);
    let shown = command(&place, &["get", "Kho"]).exits(0);
    let hint = "s1post monitor vault \"Kho\" --allow-scripts";
    assert!(shown.out.contains(hint), "{}", shown.out);

    // With nobody to answer, nothing is allowed, but the script is still printed to be read.
    let asked = vault(&["--allow-scripts"]).exits(2);
    assert!(asked.out.contains(SCRIPT), "{}", asked.out);
    assert!(asked.err.contains("--yes"), "{}", asked.err);
    command(&place, &["run", "Kho"]).exits(1);
    // With JSON the script is not printed, so there is nothing to ask about.
    let unread = vault(&["--allow-scripts", "--json"]).exits(2);
    assert!(unread.err.contains("--json"), "{}", unread.err);

    let allowed = vault(&["--allow-scripts", "--yes"]).exits(0);
    assert!(allowed.out.contains("Hỏi kho"), "{}", allowed.out);
    assert!(allowed.out.contains("ma-kho"), "{}", allowed.out);
    assert!(!allowed.out.contains("gia-tri-thu"), "{}", allowed.out);
    command(&place, &["run", "Kho"]).exits(0);
    let sent = place.server.requests();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].header("x-ma"), Some("gia-tri-thu-4821"));
    let again = vault(&["--allow-scripts", "--yes"]).exits(0);
    assert!(again.out.contains("No script is waiting"), "{}", again.out);

    vault(&["--revoke-scripts"]).exits(0);
    command(&place, &["run", "Kho"]).exits(1);
    assert_eq!(place.server.requests().len(), 1);
}
