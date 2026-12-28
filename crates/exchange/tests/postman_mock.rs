//! Read a `postman/mocks` folder into s1post mocks.

use std::{fs, path::Path};

use s1post_exchange::postman_mocks;
use s1post_store::MockAnswers;

fn fixture(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/postman-mocks")
        .join(name)
}

#[test]
fn each_folder_becomes_a_code_mock_and_what_cannot_come_along_is_listed() {
    let found = postman_mocks(&fixture("postman/mocks")).unwrap();
    assert_eq!(found.len(), 2);
    let cart = &found[0];
    let doc = &cart.doc;
    assert_eq!(
        (doc.name.as_str(), doc.port, doc.answers),
        ("Giỏ hàng", 4600, MockAnswers::Code)
    );
    assert_eq!(doc.max_body.as_deref(), Some("2mb"));
    assert_eq!(doc.extra["origin"], "api.example.com");
    assert_eq!(doc.extra["interceptRequests"], false);
    let names: Vec<_> = doc
        .scenarios
        .iter()
        .map(|one| (one.name.as_str(), one.default))
        .collect();
    assert_eq!(names, [("default", true), ("out-of-stock", false)]);
    assert!(
        doc.scenarios[0]
            .code
            .as_deref()
            .unwrap()
            .contains("// @endpoint GET /products")
    );
    assert_eq!(doc.helpers.as_ref().unwrap()[0].name, "price");
    let files: Vec<_> = cart
        .files
        .iter()
        .map(|(path, _)| path.to_str().unwrap())
        .collect();
    assert_eq!(files, ["data/products.json"]);
    let said = cart.warnings.join("\n");
    for part in ["publishedId", "Out Of Stock", "out-of-stock", "behaviors"] {
        assert!(said.contains(part), "{said}");
    }

    let plain = &found[1];
    assert_eq!(plain.doc.name, "plain");
    assert_eq!(plain.doc.scenarios[0].name, "default");
    assert!(plain.doc.scenarios[0].code.is_some());
    assert_eq!(plain.warnings, Vec::<String>::new());

    assert_eq!(
        postman_mocks(&fixture("postman/mocks/plain"))
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn scripts_with_unusual_names_are_copied_as_they_are() {
    let dir = tempfile::tempdir().unwrap();
    let mock = dir.path();
    for (path, code) in [
        ("config.yaml", "mockSrc: chinh.js\n"),
        ("chinh.js", "require('./lib/gia.tien');"),
        ("default.js", "// used by nobody"),
        ("Khác.js", "module.exports = 1;"),
        ("lib/gia.tien.js", "module.exports = 2;"),
        ("lib/sau/x.js", "module.exports = 3;"),
        ("lib/thuong.js", "module.exports = 4;"),
    ] {
        fs::create_dir_all(mock.join(path).parent().unwrap()).unwrap();
        fs::write(mock.join(path), code).unwrap();
    }
    let found = postman_mocks(mock).unwrap().remove(0);
    let helpers = found.doc.helpers.unwrap();
    let helpers: Vec<_> = helpers.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(helpers, ["thuong"]);
    let files: Vec<_> = found
        .files
        .iter()
        .map(|(path, _)| path.to_str().unwrap())
        .collect();
    assert_eq!(files, ["Khác.js", "lib/gia.tien.js", "lib/sau/x.js"]);
    assert_eq!(found.warnings.len(), 1, "{:?}", found.warnings);
    assert!(found.warnings[0].contains("`default.js` because it has the same file name"));
}

#[test]
fn files_outside_the_folder_are_never_read() {
    let dir = tempfile::tempdir().unwrap();
    let mock = dir.path().join("mocks/a");
    fs::create_dir_all(&mock).unwrap();
    fs::write(dir.path().join("rieng.js"), "module.exports = 'ngoài';").unwrap();
    fs::write(dir.path().join("rieng.json"), "{}").unwrap();
    fs::write(
        mock.join("config.yaml"),
        "scenarios:\n  - name: default\n    implementation: ../../rieng.js\n",
    )
    .unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(dir.path().join("rieng.json"), mock.join("du-lieu.json")).unwrap();
    let found = postman_mocks(&mock).unwrap();
    assert_eq!(found[0].doc.scenarios[0].code, None);
    assert_eq!(found[0].files, []);
    assert!(
        found[0].warnings.join("\n").contains("rieng.js"),
        "{:?}",
        found[0].warnings
    );

    let empty = tempfile::tempdir().unwrap();
    let error = postman_mocks(empty.path()).unwrap_err();
    assert!(error.message.contains("config.yaml"), "{}", error.message);
}
