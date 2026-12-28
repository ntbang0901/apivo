//! Compares whole runs with the reference engine: requests on the wire, tests, console, errors and variables. To regenerate the data, see the top of
//! tests/fixtures/generate.mjs.

#[path = "postman/compare.rs"]
mod compare;
#[path = "postman/shown.rs"]
mod shown;
mod support;

use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use compare::compare;
use s1post_core::Scope;
use s1post_model::{RowFormat, Settings, parse_rows, parse_scope};
use s1post_runner::{FileAccess, Limits, RunOptions, RunnerConfig};
use s1post_testkit::Server;
use serde_json::{Value, json};
use shown::{shown, without_port};

fn scope(values: &Value) -> Scope {
    parse_scope(json!({ "values": values }).to_string().as_bytes()).unwrap()
}

fn options(case: &Value) -> RunOptions {
    let data = match &case["data"] {
        Value::Null => vec![],
        rows => parse_rows(rows.to_string().as_bytes(), RowFormat::Json).unwrap(),
    };
    RunOptions {
        environment: scope(&case["environment"]),
        globals: scope(&case["globals"]),
        data: data.into(),
        iterations: case["iterations"].as_u64().map(|count| count as u32),
        settings: Settings(case["settings"].as_object().cloned().unwrap_or_default()),
        stop_on_failure: case["stopOnFailure"] == true,
        limits: Limits {
            request: Some(Duration::from_secs(10)),
            script: Some(Duration::from_secs(5)),
            total: None,
        },
        ..RunOptions::default()
    }
}

/// Our result and our warnings, which the reference engine lacks and so are not part of the result.
async fn run(case: &Value) -> (Value, Vec<String>) {
    let written = case.to_string();
    // A port equal to a number in the case would be indistinguishable in the result.
    let (server, port) = loop {
        let server = Server::with_replies(&case["replies"]);
        let port = server.host().rsplit(':').next().unwrap().to_owned();
        if !written.contains(&port) {
            break (server, port);
        }
    };
    let case: Value = serde_json::from_str(&written.replace("__BASE__", &server.url(""))).unwrap();
    let folder = tempfile::tempdir().unwrap();
    for (name, content) in case["files"].as_object().into_iter().flatten() {
        fs::write(folder.path().join(name), content.as_str().unwrap()).unwrap();
    }
    let config = RunnerConfig::new(FileAccess::new(folder.path().to_owned()));
    let ran = support::run_with(config, case["collection"].clone(), options(&case)).await;
    let actual = without_port(&shown(&ran, &server.requests()).to_string(), &port);
    let warnings = ran
        .warnings()
        .iter()
        .map(|it| without_port(it, &port))
        .collect();
    (serde_json::from_str(&actual).unwrap(), warnings)
}

/// The differences within one fixture file.
async fn differences(file: &Path) -> Vec<String> {
    let cases: Vec<Value> = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
    assert!(!cases.is_empty());
    let mut found = vec![];
    for case in &cases {
        let (actual, warnings) = run(case).await;
        let mut places = vec![];
        compare("", &case["expected"], &actual, &mut places);
        if let Some(expected) = case.get("warnings") {
            compare("warnings", expected, &json!(warnings), &mut places);
        }
        if !places.is_empty() && !warnings.is_empty() {
            places.push(format!("s1post warned: {warnings:?}"));
        }
        found.extend(
            places
                .iter()
                .map(|place| format!("{}: {place}", case["name"])),
        );
    }
    found
}

/// S1POST_CASES is a file shaped like those in expected/, or a directory of them. Used while writing a new
/// group and for cases random.mjs generates.
#[tokio::test]
#[ignore = "needs S1POST_CASES"]
async fn cases_from_the_environment() {
    let path = std::env::var_os("S1POST_CASES").expect("S1POST_CASES is not set");
    let path = PathBuf::from(path);
    let files = match fs::read_dir(&path) {
        Ok(entries) => entries.map(|entry| entry.unwrap().path()).collect(),
        Err(_) => vec![path],
    };
    let mut found = vec![];
    for file in &files {
        found.extend(differences(file).await);
    }
    assert!(
        found.is_empty(),
        "{} differences from Postman\n{}",
        found.len(),
        found.join("\n")
    );
}

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/expected")
}

macro_rules! groups {
    ($($group:ident)*) => {
        /// Separate so group names do not clash with the function names above.
        mod group {
            use super::*;

            $(#[tokio::test]
            async fn $group() {
                let file = folder().join(concat!(stringify!($group), ".json"));
                let found = differences(&file).await;
                assert!(found.is_empty(), "{} differences from Postman\n{}", found.len(), found.join("\n"));
            })*
        }

        #[test]
        fn every_group_is_checked() {
            let files = fs::read_dir(folder()).unwrap().map(|entry| entry.unwrap().path());
            let mut found: Vec<_> = files
                .map(|path| path.file_stem().unwrap().to_string_lossy().into_owned())
                .collect();
            found.sort();
            assert_eq!(found, [$(stringify!($group)),*]);
        }
    };
}

groups! {
    flow_iterations
    flow_next
    flow_next_empty
    flow_next_reset
    flow_order
    flow_settings
    flow_settings_redirect
    flow_skip
    flow_stop
    flow_stop_at_once
    network_auth
    network_auth_digest
    network_auth_digest_reuse
    network_auth_signed
    network_auth_url
    network_cookie_flow
    network_cookie_redirect
    network_cookie_unnamed
    network_cookies
    network_errors
    network_errors_unsent
    network_location
    network_location_ignored
    network_protocol
    network_redirect
    network_redirect_host
    network_redirect_stop
    network_response
    network_response_size
    request_body_file
    request_comments
    request_comments_by_type
    request_differs
    request_differs_body
    request_errors
    request_file_types
    request_files
    request_form_fields
    request_forms
    request_framing
    request_graphql
    request_headers
    request_methods
    request_path_query
    request_raw
    request_unsent
    request_url
    request_variables
    script_async_errors
    script_callbacks
    script_console
    script_console_plain
    script_cookies
    script_cookies_copied
    script_cookies_encoded
    script_declarations
    script_events
    script_events_nested
    script_everyday
    script_everyday_data
    script_everyday_engine
    script_everyday_signing
    script_host
    script_host_network
    script_intl
    script_js
    script_js_engine
    script_legacy
    script_legacy_sugar
    script_request
    script_request_auth
    script_request_auth_flat
    script_request_body
    script_request_body_empty
    script_request_body_lists
    script_request_cleared
    script_request_edits
    script_request_emptied
    script_request_sent
    script_request_sent_parts
    script_request_sent_url
    script_request_substitute
    script_request_text
    script_response
    script_response_info
    script_response_reason
    script_run_request
    script_run_request_failures
    script_sandbox
    script_sandbox_intl
    script_send_request
    script_send_request_comments
    script_send_request_errors
    script_send_request_headers
    script_shared_globals
    script_shared_pm
    script_tests
    script_tests_message
    script_tests_without_content
    script_values
    script_values_order
    script_values_undefined
    script_variables
    script_variables_disabled
    script_variables_kept
    script_variables_types
    script_visualizer
    script_visualizer_edited
    variables
    variables_typed
}
