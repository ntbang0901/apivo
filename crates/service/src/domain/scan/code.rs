//! Recognises mock code in scan results and Git history.

pub(super) fn is_mock_code(pointer: &str) -> bool {
    let is_listed = pointer.starts_with("/scenarios/") || pointer.starts_with("/helpers/");
    is_listed && pointer.ends_with("/code")
}

/// This `.js` file belongs to a mock or the shared mock directory. `path` is relative to the
/// workspace.
pub(super) fn is_script_of_mocks(path: &str, is_mock: impl Fn(&str) -> bool) -> bool {
    let mut parts = path.split('/');
    if parts.next() != Some("mocks") || !path.ends_with(".js") || path.contains("/node_modules/") {
        return false;
    }
    let home = parts.next().unwrap_or_default();
    parts.next().is_some() && (home == "_lib" || is_mock(&format!("mocks/{home}/mock.yaml")))
}
