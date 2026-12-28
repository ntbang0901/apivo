//! Runs the cases in `tests/cases` and compares them with the results recorded in `tests/fixtures`.
//!
//! Regenerate the results with `node tests/generate.mjs`.

mod support;

use serde_json::{Map, Value};

fn check(cases: &str, fixture: &str) {
    let fixture: Map<String, Value> = serde_json::from_str(fixture).unwrap();
    let blocks: Vec<_> = cases
        .split("//# ")
        .skip(1)
        .map(|b| b.split_once('\n').unwrap())
        .collect();
    assert_eq!(blocks.len(), fixture.len(), "rerun node tests/generate.mjs");
    let mut wrong = vec![];
    for (name, body) in blocks {
        let expected = fixture[name.trim()].as_str().unwrap();
        let actual = support::run(body);
        if actual != expected {
            wrong.push(format!("{name}\n  expected: {expected}\n  got: {actual}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} cases failed:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

macro_rules! groups {
    ($($name:ident)*) => {
        $(#[test]
        fn $name() {
            check(
                include_str!(concat!("cases/", stringify!($name), ".js")),
                include_str!(concat!("fixtures/", stringify!($name), ".json")),
            );
        })*

        #[test]
        fn every_case_file_is_listed() {
            let listed = [$(stringify!($name)),*];
            for entry in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/cases")).unwrap() {
                let path = entry.unwrap().path();
                let stem = path.file_stem().unwrap().to_str().unwrap();
                assert!(listed.contains(&stem), "{stem}.js has not been added to groups!");
            }
        }
    };
}

groups! {
    clone crypto_aes crypto_asym crypto_basic crypto_kdf encoding events files node_buffer node_modules shape streams url
}
