use std::{env, fs, path::Path};

/// Giao diện biên dịch với file này, nên file cũ nghĩa là hai bên đang hiểu nhau sai.
#[test]
fn the_typescript_types_are_up_to_date() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src/engine/api.ts");
    let now = s1post_service::bindings();
    if env::var_os("S1POST_WRITE_BINDINGS").is_some() {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, &now).unwrap();
    }
    let saved = fs::read_to_string(&path).unwrap_or_default();
    assert!(
        saved == now,
        "app/src/engine/api.ts đã cũ, chạy `pnpm bindings` trong app/"
    );
}
