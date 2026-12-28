//! Values that look like secrets are not written to files: workspace files get committed to Git, and
//! shell history keeps what was typed.

use s1post_runner::Redactor;
use s1post_shared::search::auth;

use crate::fail::Fail;

fn refuse(what: &str) -> Fail {
    Fail::refused(format!(
        "the value of {what} looks like a secret, so it is not written to the file. Write {{{{variable-name}}}} and set it with s1post env set <ENV> <variable-name> --secret, or use {{{{vault:item}}}}"
    ))
}

/// Headers, query params and form fields.
pub fn field(name: &str, value: &str) -> Result<(), Fail> {
    if value.contains("{{") || Redactor::new().field(name, value) == value {
        return Ok(());
    }
    Err(refuse(name))
}

pub fn url(url: &str) -> Result<(), Fail> {
    if Redactor::new().url(url) == url {
        return Ok(());
    }
    Err(refuse("URL"))
}

/// Parameters of the authorization.
pub fn auth_param(name: &str, value: &str) -> Result<(), Fail> {
    if value.is_empty() || value.contains("{{") || !auth::is_secret(name) {
        return Ok(());
    }
    Err(refuse(name))
}
