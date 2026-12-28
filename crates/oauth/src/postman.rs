//! Auth types the app has that the Postman format does not.

use s1post_core::Auth;

use crate::KIND;

/// Why this auth will not work once exported to the Postman format. `None` when the format covers it.
pub fn missing_in_postman(auth: &Auth) -> Option<&'static str> {
    let is = |name: &str, value: &str| auth.text(name).as_deref() == Some(value);
    match auth.kind.as_str() {
        "loginRequest" => Some(
            "the Postman format cannot get a token from a login request. Replace it with a pre-request script \
             or an OAuth 2.0 grant",
        ),
        KIND if is("grant_type", "device_code") => {
            Some("the Postman format has no device code grant. Choose another grant type")
        }
        "awsv4" if auth.text("profile").is_some() => Some(
            "the Postman format cannot read keys from a local AWS profile. Put the keys in variables",
        ),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_our_own_ways_are_named() {
        let device = Auth::new(KIND).with("grant_type", "device_code");
        let profile = Auth::new("awsv4").with("profile", "");
        for auth in [Auth::new("loginRequest"), device, profile] {
            assert!(missing_in_postman(&auth).is_some(), "{auth:?}");
        }
        let password = Auth::new(KIND).with("grant_type", "password_credentials");
        for auth in [
            Auth::new("bearer"),
            password,
            Auth::new("awsv4").with("accessKey", "AK"),
        ] {
            assert_eq!(missing_in_postman(&auth), None);
        }
    }
}
