//! What coding agents and scripts need: `describe`, `completion`, `collection score`, `from-newman`.

mod space;
mod support;

use std::process;

use s1post_store::{DatasetDoc, Doc, MockDoc, SourceDoc, ViewDoc};
use serde_json::{Value, json};
use support::{Place, Ran};

fn at(place: &Place, args: &[&str], stdin: &str) -> Ran {
    let mut command = place.command(args);
    command.current_dir(place.path("w"));
    support::feed(command, stdin.as_bytes())
}

fn ok(place: &Place, args: &[&str]) -> Ran {
    at(place, args, "").exits(0)
}

fn shop(place: &Place) {
    space::workspace(place);
    ok(place, &["env", "create", "Thử", "base=https://thu.test"]);
    ok(place, &["collection", "create", "Cửa hàng"]);
    ok(
        place,
        &[
            "request",
            "create",
            "Cửa hàng",
            "New Request",
            "--url",
            "https://api.test/don",
        ],
    );
    ok(
        place,
        &[
            "request",
            "create",
            "Cửa hàng",
            "Xem đơn 🛒",
            "--url",
            "{{base}}/don/{{ma}}",
            "--description",
            "Một đơn theo mã",
            "--param",
            "gon=1",
            "-H",
            "X-Kênh: web",
            "--script-after",
            "pm.test('được', () => {});",
        ],
    );
}

#[test]
fn commands_are_described_from_their_own_definition() {
    let place = Place::new();
    let all = place.s1post(&["describe", "--json"]).exits(0).json();
    let commands = all["commands"].as_array().unwrap();
    let update = commands
        .iter()
        .find(|one| one["name"] == "request update")
        .unwrap();
    let args = update["args"].as_array().unwrap();
    let header = args.iter().find(|arg| arg["name"] == "--header").unwrap();
    assert_eq!(
        (&header["short"], &header["repeatable"]),
        (&json!("-H"), &json!(true))
    );
    assert!(commands.iter().all(|one| one["name"] != "request"));
    let shown = place.s1post(&["describe"]).exits(0);
    assert!(
        shown.out.contains("s1post workspace context"),
        "{}",
        shown.out
    );
}

#[test]
fn an_item_is_described_with_what_an_agent_needs() {
    let place = Place::new();
    shop(&place);
    let text = ok(&place, &["describe", "Cửa hàng/Xem đơn 🛒"]).out;
    for part in [
        "# request: Cửa hàng/Xem đơn 🛒",
        "`GET {{base}}/don/{{ma}}`",
        "- `gon` = `1`",
        "Một đơn theo mã",
        "- `X-Kênh` = `web`",
        "- `{{base}}`: environment Thử",
        "- `{{ma}}`: not declared anywhere",
        "pm.test('được'",
    ] {
        assert!(text.contains(part), "missing {part}:\n{text}");
    }
    let group = ok(&place, &["describe", "Cửa hàng", "--json"]).json();
    assert!(
        group["markdown"]
            .as_str()
            .unwrap()
            .contains("- GET Xem đơn 🛒"),
        "{group}"
    );
    let environment = ok(&place, &["describe", "Thử"]).out;
    assert!(
        environment.contains("`base`: `https://thu.test`"),
        "{environment}"
    );
    at(&place, &["describe", "Không có"], "").exits(2);
}

#[test]
fn a_collection_is_scored_with_what_to_fix_first() {
    let place = Place::new();
    shop(&place);
    let report = ok(&place, &["collection", "score", "Cửa hàng", "--json"]).json();
    let score = report["score"].as_u64().unwrap();
    assert!((1..100).contains(&score), "{report}");
    let check = |id: &str| -> Value {
        let all = report["checks"].as_array().unwrap();
        all.iter().find(|one| one["id"] == id).unwrap().clone()
    };
    assert_eq!(check("name")["missing"], json!(["Cửa hàng/New Request"]));
    assert_eq!(check("requestDescription")["passed"], 1);
    let shown = ok(&place, &["collection", "score", "Cửa hàng"]).out;
    assert!(
        shown.contains("/100") && shown.contains("Requests without a response example"),
        "{shown}"
    );
    at(
        &place,
        &["collection", "score", "Cửa hàng", "--min-score", "90"],
        "",
    )
    .exits(1);
    at(
        &place,
        &["collection", "score", "Cửa hàng", "--min-score", "0"],
        "",
    )
    .exits(0);
}

#[test]
fn completion_scripts_offer_commands_and_flags() {
    let place = Place::new();
    for (shell, checker) in [("bash", "bash"), ("zsh", "zsh")] {
        let script = place.s1post(&["completion", shell]).exits(0).out;
        place.file("tu-dien", script);
        let checked = process::Command::new(checker)
            .arg("-n")
            .arg(place.path("tu-dien"))
            .status();
        // Linux CI machines often lack zsh; the bash test below is mandatory.
        if shell == "zsh"
            && matches!(&checked, Err(error) if error.kind() == std::io::ErrorKind::NotFound)
        {
            continue;
        }
        assert!(checked.unwrap().success(), "{shell}");
    }
    place.file("tu-dien", place.s1post(&["completion", "bash"]).out);
    let complete = |words: &str, last: usize| {
        let script = format!(
            "source ./tu-dien; COMP_WORDS=({words}); COMP_CWORD={last}; _s1post; echo ${{COMPREPLY[@]}}"
        );
        let done = process::Command::new("bash")
            .args(["-c", &script])
            .current_dir(place.dir.path())
            .output()
            .unwrap();
        String::from_utf8(done.stdout).unwrap()
    };
    assert_eq!(complete("s1post req", 1).trim(), "request");
    assert_eq!(complete("s1post request up", 2).trim(), "update");
    assert_eq!(
        complete("s1post request update Xem --remove-h", 4).trim(),
        "--remove-header"
    );
    let fish = place.s1post(&["completion", "fish"]).exits(0).out;
    assert!(fish.contains("-a score"), "{fish}");
}

#[test]
fn a_newman_command_and_pending_scripts_are_handled() {
    let place = Place::new();
    let ran = place
        .s1post(&[
            "from-newman",
            "--json",
            "--",
            "newman",
            "run",
            "c.json",
            "-r",
            "cli,htmlextra",
        ])
        .exits(0)
        .json();
    assert_eq!(ran["command"], "s1post run c.json -r cli");
    assert_eq!(ran["notes"].as_array().unwrap().len(), 1);
    place.s1post(&["from-newman", "newman --version"]).exits(2);

    let hint = place
        .s1post(&["run", "c.json", "-r", "html=bao-cao.html"])
        .exits(2);
    assert!(
        hint.err.contains("--report html=bao-cao.html"),
        "{}",
        hint.err
    );
    let old = place.s1post(&["secret", "list", "--json", "--lạ"]).exits(2);
    assert_eq!(old.json()["error"]["code"], "usage");

    shop(&place);
    ok(
        &place,
        &[
            "request",
            "create",
            "Cửa hàng",
            "Cũ",
            "--script-before",
            "var a = '${=1+1}';",
        ],
    );
    at(&place, &["lint", "--scripts"], "").exits(1);
    let pending = ok(&place, &["lint", "--scripts", "--allow-pending", "--json"]).json();
    assert!(pending.to_string().contains("warning"), "{pending}");
}

#[test]
fn a_dataset_is_counted_listed_and_described() {
    let place = Place::new();
    let mut files = space::workspace(&place);
    let doc = DatasetDoc {
        name: "Khách hàng".to_owned(),
        description: "Khách của quán".to_owned(),
        sources: vec![SourceDoc {
            id: "s1".to_owned(),
            name: "khach".to_owned(),
            path: "data/khach.csv".to_owned(),
            ..SourceDoc::default()
        }],
        views: vec![ViewDoc {
            id: "v1".to_owned(),
            name: "moi".to_owned(),
            query: "select * from khach".to_owned(),
            ..ViewDoc::default()
        }],
        ..DatasetDoc::default()
    };
    files.add(Doc::Dataset(Box::new(doc)), &space::TOP).unwrap();

    let got = ok(&place, &["workspace", "get", "--json"]).json();
    assert_eq!(got["counts"]["datasets"], 1);
    assert_eq!(got["elements"]["datasets"][0]["name"], "Khách hàng");
    let context = ok(
        &place,
        &["workspace", "context", "--section", "datasets", "--json"],
    )
    .json();
    assert_eq!(context["sections"]["datasets"][0]["sources"][0], "khach");
    assert_eq!(context["sections"]["datasets"][0]["views"][0], "moi");

    let shown = ok(&place, &["describe", "Khách hàng"]).out;
    for part in [
        "# dataset: Khách hàng",
        "Khách của quán",
        "`khach`",
        "data/khach.csv",
        "select * from khach",
    ] {
        assert!(shown.contains(part), "{part}\n{shown}");
    }
}

#[test]
fn output_can_be_turned_off_or_coloured() {
    let place = Place::new();
    shop(&place);
    let quiet = ok(&place, &["workspace", "get", "--silent"]);
    assert_eq!((quiet.out.as_str(), quiet.err.as_str()), ("", ""));
    let quiet = ok(&place, &["request", "list", "--silent", "--json"]);
    assert_eq!(quiet.out, "");
    // Errors must still be said, or the caller is left with only the exit code.
    let wrong = at(&place, &["request", "get", "không có", "--silent"], "").exits(2);
    assert!(wrong.err.contains("không có"), "{}", wrong.err);

    std::fs::write(place.path("w/environments/hong.yaml"), "name: [\n").unwrap();
    let plain = at(&place, &["lint"], "").exits(1);
    assert!(!plain.out.contains('\u{1b}'), "{}", plain.out);
    let coloured = at(&place, &["lint", "--color", "on"], "").exits(1);
    assert!(coloured.out.contains("\u{1b}[31m"), "{}", coloured.out);
    let silent = at(&place, &["lint", "--silent"], "").exits(1);
    assert_eq!((silent.out.as_str(), silent.err.as_str()), ("", ""));
}

#[test]
fn a_report_of_lint_and_score_can_be_kept_in_a_file() {
    let place = Place::new();
    shop(&place);
    ok(
        &place,
        &[
            "request",
            "create",
            "Cửa hàng",
            "<script>alert(1)</script>",
            "--url",
            "http://x.test",
        ],
    );
    ok(
        &place,
        &["collection", "score", "Cửa hàng", "--export", "diem.html"],
    );
    let html = place.read("w/diem.html");
    assert!(html.starts_with("<!doctype html>"), "{html}");
    assert!(html.contains("Cửa hàng") && html.contains("/100"), "{html}");
    assert!(!html.contains("<script>"), "{html}");

    std::fs::write(place.path("w/environments/hong.yaml"), "name: [\n").unwrap();
    let table = at(&place, &["lint", "--format", "csv", "-f", "warning"], "").exits(1);
    let mut lines = table.out.lines();
    assert_eq!(lines.next(), Some("file,line,column,severity,code,message"));
    assert!(lines.next().unwrap().contains("hong.yaml"), "{}", table.out);
}

#[test]
fn a_man_page_is_made_from_the_same_definition() {
    let place = Place::new();
    let page = place.s1post(&["describe", "--man"]).exits(0).out;
    assert!(page.starts_with(".TH S1POST 1"), "{page}");
    for part in [".SH NAME", "s1post request update", "\\-\\-script\\-after"] {
        assert!(page.contains(part), "{part}");
    }
    // man reads a line starting with a dot or single quote as a command.
    assert!(!page.lines().any(|line| line.starts_with('\'')), "{page}");
}

#[test]
fn the_version_is_asked_either_way_and_limits_are_explained_in_one_language() {
    let place = Place::new();
    let long = place.s1post(&["--version"]).exits(0).out;
    assert_eq!(place.s1post(&["-v"]).exits(0).out, long);
    assert_eq!(place.s1post(&["-V"]).exits(0).out, long);
    for command in [
        &["search"][..],
        &["workspace", "activity"],
        &["workspace", "context"],
    ] {
        let help = place.s1post(&[command, &["--help"]].concat()).exits(0).out;
        assert!(
            !help.contains("default:") && help.contains("Defaults to"),
            "{help}"
        );
    }
}

#[test]
fn a_mock_and_the_global_variables_are_described() {
    let place = Place::new();
    let mut files = space::workspace(&place);
    let doc = MockDoc {
        name: "Giả lập kho".to_owned(),
        description: "Trả lời thay cho kho".to_owned(),
        collection: Some("không còn".to_owned()),
        port: 4123,
        ..MockDoc::default()
    };
    files.add(Doc::Mock(Box::new(doc)), &space::TOP).unwrap();
    let shown = ok(&place, &["describe", "Giả lập kho"]).out;
    for part in [
        "# mock",
        "Port: 4123",
        "Trả lời thay cho kho",
        "(no longer in the workspace)",
        "- default (default)",
    ] {
        assert!(shown.contains(part), "missing {part}:\n{shown}");
    }
    ok(&place, &["globals", "set", "ngon_ngu=vi"]);
    let shown = ok(&place, &["describe", "globals"]).out;
    assert!(shown.contains("`ngon_ngu`: `vi`"), "{shown}");
}
