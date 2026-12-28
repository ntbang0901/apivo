//! `require` of a file next to the mock. No path, symlinks included, gets out of the `mocks` folder.

use std::{
    fs,
    path::{Component, Path, PathBuf},
};

use s1post_model::parse_csv_text;
use serde_json::{Map, Value, json};

/// Each `require`d file is at most this large.
const LARGEST: u64 = 16 << 20;

/// A path relative to the mock folder, written with `/`.
fn shown(home: &Path, path: &Path) -> String {
    let (base, lead) = match path.strip_prefix(home) {
        Ok(_) => (home, ""),
        Err(_) => (home.parent().unwrap_or(home), "../"),
    };
    let rest = path.strip_prefix(base).unwrap_or(path);
    let parts: Vec<_> = rest
        .components()
        .filter_map(|part| match part {
            Component::Normal(name) => Some(name.to_string_lossy()),
            _ => None,
        })
        .collect();
    format!("{lead}{}", parts.join("/"))
}

fn candidates(target: &Path) -> impl Iterator<Item = PathBuf> {
    let with = |extension: &str| {
        let mut name = target.as_os_str().to_owned();
        name.push(extension);
        PathBuf::from(name)
    };
    [target.to_owned(), with(".js"), with(".json")].into_iter()
}

fn value(extension: &str, bytes: &[u8]) -> Result<Value, String> {
    if extension == "json" {
        let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
        return serde_json::from_slice(text).map_err(|error| error.to_string());
    }
    let rows = parse_csv_text(bytes).map_err(|error| error.to_string())?;
    let rows = rows.into_iter().map(|row| {
        let cells = row.values.into_iter();
        let cells = cells.map(|variable| (variable.key, variable.value));
        Value::Object(cells.collect::<Map<_, _>>())
    });
    Ok(Value::Array(rows.collect()))
}

/// `name` is `require`d from the file `from`. Returns `{ path, code }` for JavaScript, `{ path, value }` for
/// data.
pub(super) fn require(home: &Path, from: &str, name: &str) -> Result<Value, String> {
    let refuse = |why: &str| format!("require('{name}'): {why}");
    let outside = || refuse("it is outside the mocks folder, so it was not read");
    let missing = || {
        let mut error = refuse("there is no such file next to the mock");
        error.push_str(". Only .js, .json and .csv files can be read");
        error
    };
    let home = home.canonicalize().map_err(|_| missing())?;
    let mocks = home.parent().ok_or_else(missing)?.to_owned();
    if Path::new(name).is_absolute() {
        return Err(outside());
    }
    let target = home.join(from).with_file_name("").join(name);
    let found = candidates(&target).find(|path| path.is_file());
    let path = found
        .ok_or_else(missing)?
        .canonicalize()
        .map_err(|_| missing())?;
    if !path.starts_with(&mocks) {
        return Err(outside());
    }
    let extension = path
        .extension()
        .and_then(|end| end.to_str())
        .unwrap_or_default();
    if !["js", "json", "csv"].contains(&extension) {
        return Err(missing());
    }
    let size = fs::metadata(&path).map_err(|_| missing())?.len();
    if size > LARGEST {
        return Err(refuse("the file is larger than 16 MB, so it was not read"));
    }
    let bytes = fs::read(&path).map_err(|_| missing())?;
    let path = shown(&home, &path);
    if extension == "js" {
        let code = String::from_utf8(bytes).map_err(|_| refuse("the file is not UTF-8 text"))?;
        return Ok(json!({ "path": path, "code": code }));
    }
    let value = value(extension, &bytes)
        .map_err(|error| refuse(&format!("could not read the data file: {error}")))?;
    Ok(json!({ "path": path, "value": value }))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use serde_json::json;

    use super::require;

    fn mocks() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for (path, content) in [
            ("secret.js", "must not be read"),
            ("mocks/shop/lib/rest.js", "exports.a = 1"),
            ("mocks/shop/data/items.csv", "id,name\n1,Trà\n"),
            ("mocks/_lib/money.js", "exports.b = 2"),
        ] {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }
        dir
    }

    #[test]
    fn files_of_the_mock_and_the_shared_folder_are_found() {
        let dir = mocks();
        let home = dir.path().join("mocks/shop");
        let rest = require(&home, "default.js", "./lib/rest").unwrap();
        assert_eq!(
            rest,
            json!({ "path": "lib/rest.js", "code": "exports.a = 1" })
        );
        let shared = require(&home, "lib/rest.js", "../../_lib/money.js").unwrap();
        assert_eq!(shared["path"], "../_lib/money.js");
        let back = require(&home, "../_lib/money.js", "../shop/data/items.csv").unwrap();
        assert_eq!(
            back,
            json!({ "path": "data/items.csv", "value": [{ "id": "1", "name": "Trà" }] })
        );
    }

    #[test]
    fn nothing_outside_the_mocks_folder_can_be_read() {
        let dir = mocks();
        let home = dir.path().join("mocks/shop");
        std::os::unix::fs::symlink(dir.path().join("secret.js"), home.join("link.js")).unwrap();
        let absolute = dir.path().join("secret.js").display().to_string();
        for name in ["../../secret.js", "./link.js", absolute.as_str()] {
            let refused = require(&home, "default.js", name).unwrap_err();
            assert!(
                refused.contains("outside the mocks folder"),
                "{name}: {refused}"
            );
            assert!(!refused.contains("must not be read"));
        }
        assert!(
            require(&home, "default.js", "./none")
                .unwrap_err()
                .contains("no such file")
        );
    }
}
