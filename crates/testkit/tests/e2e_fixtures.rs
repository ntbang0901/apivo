use std::{fs, path::PathBuf};

const WRITE: &str = "S1POST_WRITE_FIXTURES";

#[test]
fn the_ui_test_grpc_server_uses_the_current_definition() {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../app/tests/e2e/grpc/fixtures.json");
    let mut built = serde_json::to_string_pretty(&s1post_testkit::grpc::e2e_fixtures())
        .expect("JSON can be written");
    built.push('\n');
    if std::env::var_os(WRITE).is_some() {
        fs::create_dir_all(path.parent().expect("has a parent directory"))
            .expect("create the directory");
        fs::write(&path, &built).expect("write the file");
    }
    let kept = fs::read_to_string(&path).unwrap_or_default();
    assert!(
        kept == built,
        "shop.proto changed: run the test again with {WRITE}=1 to write {}",
        path.display()
    );
}
