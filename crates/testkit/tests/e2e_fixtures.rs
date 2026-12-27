use std::{fs, path::PathBuf};

const WRITE: &str = "S1POST_WRITE_FIXTURES";

#[test]
fn server_grpc_cua_test_giao_dien_dung_dung_dinh_nghia_hien_tai() {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../app/tests/e2e/grpc/fixtures.json");
    let mut built = serde_json::to_string_pretty(&s1post_testkit::grpc::e2e_fixtures())
        .expect("JSON viết được");
    built.push('\n');
    if std::env::var_os(WRITE).is_some() {
        fs::create_dir_all(path.parent().expect("có thư mục cha")).expect("tạo thư mục");
        fs::write(&path, &built).expect("ghi file");
    }
    let kept = fs::read_to_string(&path).unwrap_or_default();
    assert!(
        kept == built,
        "shop.proto đã đổi: chạy lại test với {WRITE}=1 để ghi {}",
        path.display()
    );
}
