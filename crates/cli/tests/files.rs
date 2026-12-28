//! What gets written to disk, and what must not be touched.

mod support;

use std::{fs, process::Command};

use serde_json::{Value, json};
use support::{FAIL, PASS, Place, get};

fn environment() -> Value {
    json!({"name": "E", "values": [{"key": "cũ", "value": "x".repeat(20_000)}]})
}

#[test]
fn one_broken_report_does_not_lose_the_others() {
    let place = Place::new();
    place.collection(json!([get("A", "/a", "pm.environment.set('mới', 1);")]));
    // The second collection writes r-2.json, and that place gets taken after it was checked.
    let blocker = format!("{}/r-2.json", place.dir.path().display());
    place.named(
        "2.json",
        "Hai",
        json!([get("B", "/b", "pm.environment.set('mới', 2);")]),
    );
    let args = [
        "run",
        "c.json",
        "2.json",
        "--report",
        "json=r.json",
        "--report",
        "junit=r.xml",
        "--export-environment",
        "e.json",
        "--delay-request",
        "0",
    ];
    fs::create_dir(&blocker).unwrap();
    let ran = place.s1post(&args).exits(2);
    assert!(ran.err.contains("r-2.json"), "{}", ran.err);
    assert_eq!(
        place.server.trail(),
        "",
        "it has to be known before sending"
    );
    fs::remove_dir(&blocker).unwrap();

    place.server.reply(
        "/a",
        s1post_testkit::Reply::text("x").delay(std::time::Duration::from_secs(1)),
    );
    let child = place
        .command(&args)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    while place.server.requests().is_empty() {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    fs::create_dir(&blocker).unwrap();
    let ran = support::Ran::from(child.wait_with_output().unwrap()).exits(2);
    assert_eq!(ran.err, "Error: cannot write r-2.json: this is a folder\n");
    assert!(place.read("r.xml").contains("Hai"));
    assert_eq!(place.read_json("e.json")["values"][0]["value"], 2);
    assert!(place.path("r.json").exists());
}

#[cfg(unix)]
#[test]
fn an_environment_survives_a_write_that_fails() {
    let place = Place::new();
    place.collection(json!([get("A", "/a", PASS)]));
    place.file("e.json", environment());
    let command =
        "ulimit -f 8; exec \"$0\" run c.json --dry-run -e e.json --export-environment e.json";
    let mut limited = Command::new("/bin/sh");
    limited
        .args(["-c", command, env!("CARGO_BIN_EXE_s1post")])
        .current_dir(place.dir.path());
    assert!(!limited.output().unwrap().status.success());
    assert_eq!(place.read_json("e.json"), environment());
}

#[cfg(unix)]
#[test]
fn files_with_secrets_are_for_their_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let place = Place::new();
    place.collection(json!([get("A", "/a", PASS)]));
    let run = |more: &[&str]| {
        let args = [
            "run",
            "c.json",
            "--export-environment",
            "e.json",
            "--export-cookie-jar",
            "k.json",
            "--report",
            "json=r.json",
        ];
        place.s1post(&[&args, more].concat()).exits(0);
        ["e.json", "k.json", "r.json"].map(|name| {
            let mode = fs::metadata(place.path(name)).unwrap().permissions().mode();
            fs::remove_file(place.path(name)).unwrap();
            mode & 0o077
        })
    };
    let [environment, jar, report] = run(&[]);
    assert_eq!((environment, jar), (0, 0));
    assert_ne!(report, 0);
    assert_eq!(run(&["--show-secrets"]), [0, 0, 0]);
}

#[test]
fn nothing_the_run_reads_is_overwritten() {
    let place = Place::new();
    place.collection(json!([get("A", "/a", PASS)]));
    place.file("e.json", environment());
    let cases: &[(&[&str], &str)] = &[
        (
            &["run", "c.json", "-e", "e.json", "--report", "json=./e.json"],
            "json report would overwrite the input file ./e.json",
        ),
        (
            &["run", "c.json", "--export-environment", "c.json"],
            "--export-environment would overwrite the input file c.json",
        ),
        (
            &["run", "c.json", "--report", "json=r", "--report", "har=./r"],
            "json report and har report both write to ./r",
        ),
        (
            &[
                "run",
                "c.json",
                "--report",
                "json=r",
                "--export-globals",
                "r",
            ],
            "json report and --export-globals both write to r",
        ),
        (
            &["send", "{{x}}", "-d", "@c.json", "-o", "c.json"],
            "--output would overwrite the input file c.json",
        ),
    ];
    for (args, message) in cases {
        let ran = place.s1post(args).exits(2);
        assert_eq!(ran.err, format!("Error: {message}\n"));
    }
    assert_eq!(place.read_json("e.json"), environment());
    assert_eq!(place.server.trail(), "");

    // Writing back the file just read is how a token is kept for the next run.
    let again = [
        "run",
        "c.json",
        "-e",
        "e.json",
        "--export-environment",
        "./e.json",
        "--export-collection",
        "c.json",
        "--cookie-jar",
        "k.json",
        "--export-cookie-jar",
        "./k.json",
    ];
    place.s1post(&again).exits(0);
    place.s1post(&again).exits(0);
}

#[test]
fn a_folder_is_a_place_to_write_too() {
    let place = Place::new();
    place.collection(json!([get("A", "/a", FAIL)]));
    fs::create_dir(place.path("ra")).unwrap();
    let args = [
        "run",
        "c.json",
        "-r",
        "json",
        "--reporter-json-export",
        "ra",
        "--export-environment",
        "ra",
        "--export-globals",
        "mới/",
    ];
    place.s1post(&args).exits(1);
    let names = |folder: &str| {
        let all = fs::read_dir(place.path(folder)).unwrap();
        let mut names: Vec<_> = all
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    };
    let [environment, report] = names("ra").try_into().unwrap();
    assert!(environment.starts_with("C-20") && environment.ends_with("-environment.json"));
    assert!(report.starts_with("C-20") && report.ends_with(".json"));
    assert_eq!(names("mới").len(), 1);
}

#[test]
fn runs_at_the_same_moment_keep_their_own_reports() {
    let place = Place::new();
    place.collection(json!([get("A", "/a", PASS)]));
    let args = [
        "run",
        "c.json",
        "-r",
        "json,ndjson",
        "--export-globals",
        "g/",
    ];
    let running: Vec<_> = (0..8)
        .map(|_| {
            let mut command = place.command(&args);
            command.stderr(std::process::Stdio::piped());
            command.stdout(std::process::Stdio::null()).spawn().unwrap()
        })
        .collect();
    let mut named = vec![];
    for child in running {
        let ran = support::Ran::from(child.wait_with_output().unwrap()).exits(0);
        named.extend(ran.err.lines().map(|line| line.trim().to_owned()));
    }
    named.sort();
    named.dedup();
    let count = |folder: &str| fs::read_dir(place.path(folder)).unwrap().count();
    assert_eq!((count("s1post-reports"), count("g")), (16, 8), "{named:?}");
    let kept = named.iter().filter(|name| place.path(name).is_file());
    assert_eq!(kept.count(), 24, "{named:?}");
}

#[cfg(unix)]
#[test]
fn a_report_cut_short_on_stdout_is_an_error() {
    let place = Place::new();
    place.collection(json!([get(&"A".repeat(3000), "/a", PASS)]));
    for kind in ["json", "ndjson"] {
        let command = "trap '' XFSZ; ulimit -f 1; exec \"$0\" run c.json --silent --dry-run --report \"$1=-\" > ra";
        let mut limited = Command::new("/bin/sh");
        limited
            .args(["-c", command, env!("CARGO_BIN_EXE_s1post"), kind])
            .current_dir(place.dir.path());
        let ran = support::Ran::from(limited.output().unwrap()).exits(2);
        let said = format!("cannot write the {kind} report");
        assert!(ran.err.contains(&said), "{}", ran.err);
    }
}

#[cfg(unix)]
#[test]
fn an_environment_survives_a_full_disk_in_a_folder_that_takes_no_new_files() {
    use std::os::unix::fs::PermissionsExt;
    let place = Place::new();
    place.collection(json!([get(
        "A",
        "/a",
        "pm.environment.set('mới', 'y'.repeat(9000));"
    )]));
    fs::create_dir(place.path("ro")).unwrap();
    place.file("ro/e.json", environment());
    let lock = |mode| fs::set_permissions(place.path("ro"), fs::Permissions::from_mode(mode));
    lock(0o555).unwrap();
    let args = [
        "run",
        "c.json",
        "-e",
        "ro/e.json",
        "--export-environment",
        "ro/e.json",
    ];
    let mut limited = Command::new("/bin/sh");
    limited
        .args([
            "-c",
            "trap '' XFSZ; ulimit -f 20; exec \"$0\" \"$@\"",
            env!("CARGO_BIN_EXE_s1post"),
        ])
        .args(args)
        .current_dir(place.dir.path());
    let ran = support::Ran::from(limited.output().unwrap());
    let kept = place.read("ro/e.json");
    // With enough space the new content is written, even when shorter than the old.
    let saved = place.s1post(&args);
    let short = place.s1post(&[
        "run",
        "c.json",
        "--dry-run",
        "--export-environment",
        "ro/e.json",
    ]);
    lock(0o755).unwrap();
    assert_eq!(ran.code, 2, "{}", ran.err);
    assert_eq!(serde_json::from_str::<Value>(&kept).unwrap(), environment());
    saved.exits(0);
    short.exits(0);
    assert_eq!(place.read_json("ro/e.json")["values"], json!([]));
}
