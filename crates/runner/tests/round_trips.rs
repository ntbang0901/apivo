//! Random input for the file readers: no crashes, and writing then reading loses nothing.
//!
//! Runs few rounds by default to keep cargo test fast. To dig deeper:
//!   S1POST_FUZZ_ROUNDS=200000 cargo test --release -p s1post-runner --test round_trips
//! A failing round prints its seed; rerun just that one with S1POST_FUZZ_SEED=<number> S1POST_FUZZ_ROUNDS=1.

#[path = "round_trips/generate.rs"]
mod generate;

use std::{
    panic::{AssertUnwindSafe, catch_unwind, resume_unwind},
    time::SystemTime,
};

use generate::Random;
use s1post_core::{Scope, Scopes, Variable};
use s1post_model::{
    Collection, Encoding, Lookup, RequestDef, RowFormat, ScopeFile, UrlDef, parse_dotenv,
    parse_rows, parse_scope, scope_to_value, substitute,
};
use s1post_runner::Redactor;
use serde_json::json;

fn setting(name: &str, default: u64) -> u64 {
    std::env::var(name).map_or(default, |text| text.parse().expect("must be an integer"))
}

fn every_round(check: impl Fn(&mut Random)) {
    let first = setting("S1POST_FUZZ_SEED", 1);
    for seed in first..first + setting("S1POST_FUZZ_ROUNDS", 300) {
        if let Err(panic) = catch_unwind(AssertUnwindSafe(|| check(&mut Random::new(seed)))) {
            eprintln!("failed at S1POST_FUZZ_SEED={seed}");
            resume_unwind(panic);
        }
    }
}

fn environment_text(scope: &Scope) -> String {
    scope_to_value(scope, ScopeFile::Environment, SystemTime::UNIX_EPOCH).to_string()
}

#[test]
fn collections_keep_unknown_keys_and_settle_after_one_write() {
    every_round(|random| {
        let input = random.collection().to_string();
        let written = Collection::parse(input.as_bytes()).unwrap().to_value();
        let text = written.to_string();
        assert_eq!(
            random.marks_in(&input),
            random.marks_in(&text),
            "an unknown key was lost\n{input}"
        );
        let again = Collection::parse(text.as_bytes()).unwrap().to_value();
        assert_eq!(
            written, again,
            "the second write differs from the first\n{input}"
        );
    });
}

#[test]
fn environments_read_back_the_same() {
    every_round(|random| {
        let input = random.environment().to_string();
        let first = parse_scope(input.as_bytes()).unwrap();
        let written = environment_text(&first);
        assert_eq!(
            random.marks_in(&input),
            random.marks_in(&written),
            "an unknown key was lost\n{input}"
        );
        assert_eq!(first, parse_scope(written.as_bytes()).unwrap(), "{input}");
    });
}

#[test]
fn json_of_any_shape_does_not_panic() {
    every_round(|random| {
        let value = random.anything(6);
        let _ = Collection::from_value(&value).map(|it| it.to_value());
        let _ = RequestDef::from_value(&value).map(|it| it.to_value());
        let _ = UrlDef::from_value(&value).to_value();
        let text = value.to_string();
        let _ = parse_scope(text.as_bytes()).map(|it| environment_text(&it));
        let _ = parse_rows(text.as_bytes(), RowFormat::Json);
    });
}

#[test]
fn damaged_files_do_not_panic() {
    every_round(|random| {
        let mut bytes = random.collection().to_string().into_bytes();
        for _ in 0..random.below(6) {
            let at = random.below(bytes.len().max(1));
            match random.below(3) {
                0 => bytes.truncate(at),
                1 if at < bytes.len() => bytes[at] = random.next() as u8,
                _ => drop(bytes.splice(at..at, random.text(1).into_bytes())),
            }
        }
        let _ = Collection::parse(&bytes);
        let _ = parse_scope(&bytes);
        let _ = parse_rows(&bytes, RowFormat::Json);
        let _ = parse_rows(&bytes, RowFormat::Csv);
        let _ = parse_dotenv(&String::from_utf8_lossy(&bytes));
    });
}

#[test]
fn loose_text_does_not_panic() {
    every_round(|random| {
        let text = random.text(14);
        let _ = parse_rows(text.as_bytes(), RowFormat::Csv);
        let _ = parse_dotenv(&text);
        let nested = |name: &str| match name {
            "a" => Some("{{b}}".to_owned()),
            "b" => Some("{{c}}é".to_owned()),
            _ => None,
        };
        let _ = substitute(&text, &nested as &dyn Lookup, &mut vec![]);
    });
}

#[test]
fn urls_are_sent_the_same_after_being_saved() {
    let sent = |url: &UrlDef| {
        let wire = url
            .to_wire(Encoding::Standard)
            .map_err(|error| error.to_string());
        wire.map(|wire| (wire.host_header(), wire.target()))
    };
    every_round(|random| {
        let text = random.text(8);
        let url = UrlDef::parse(&text);
        let saved = UrlDef::from_value(&url.to_value());
        assert_eq!(url.text(), saved.text(), "{text:?}");
        assert_eq!(sent(&url), sent(&saved), "{text:?}");
        let awkward = |name: &str| (name == "a").then(|| "x/y?z#t@h:1".to_owned());
        let request = RequestDef {
            url,
            ..RequestDef::default()
        };
        let resolved = request.resolve(&awkward, &mut vec![]).url;
        let _ = (
            resolved.text(),
            resolved.to_wire(Encoding::Standard),
            resolved.to_wire(Encoding::Raw),
        );
    });
}

#[test]
fn csv_cells_keep_their_text() {
    let quoted = |cells: &[String]| {
        let cells = cells
            .iter()
            .map(|it| format!("\"{}\"", it.replace('"', "\"\"")));
        cells.collect::<Vec<_>>().join(",")
    };
    every_round(|random| {
        let names: Vec<_> = (0..1 + random.below(3))
            .map(|at| format!("c{at}{}", random.pick(&["", "é", "x y"])))
            .collect();
        let rows: Vec<Vec<_>> = (0..random.below(4))
            .map(|_| names.iter().map(|_| random.text(3)).collect())
            .collect();
        let mut csv = quoted(&names);
        for row in &rows {
            csv += random.pick(&["\n", "\r\n"]);
            csv += &quoted(row);
        }
        let read = parse_rows(csv.as_bytes(), RowFormat::Csv).unwrap();
        assert_eq!(read.len(), rows.len(), "{csv:?}");
        for (read, row) in read.iter().zip(&rows) {
            for (name, cell) in names.iter().zip(row) {
                assert_eq!(read.get(name), Some(&json!(cell)), "{csv:?}");
            }
        }
    });
}

#[test]
fn a_known_secret_is_hidden_wherever_it_stands() {
    every_round(|random| {
        let secret = format!("S3cr{}t", random.text(3));
        let mut redactor = Redactor::new();
        redactor.hide(&secret);
        let mut scopes = Scopes::default();
        let mut variable = Variable::new("k", random.anything(2));
        variable.kind = Some("secret".into());
        scopes.environment.values.push(variable);
        redactor.learn(&scopes);
        let text = format!("{}{secret}{}", random.text(8), random.text(6));
        let shown = [
            redactor.text(&text).into_owned(),
            redactor.url(&text),
            redactor.body(&text),
            redactor.field("X", &text),
            redactor.field("Authorization", &text),
            redactor.field("token", &text),
        ];
        for shown in shown {
            assert!(!shown.contains(&secret), "{secret:?} is still in {shown:?}");
        }
    });
}
