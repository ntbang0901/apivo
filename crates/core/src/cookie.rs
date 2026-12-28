use crate::WireUrl;

/// The cookie storage the HTTP client asks before sending and tells after receiving.
///
/// A trait so the client does not depend on how cookies are kept.
pub trait CookieStore: Send + Sync {
    /// The `Cookie` header value, or `None` when no cookie matches.
    fn header_for(&self, url: &WireUrl) -> Option<String>;

    /// Records the `Set-Cookie` headers of a response and returns the rejected cookies.
    fn store(&self, url: &WireUrl, set_cookie: &[String]) -> Vec<RefusedCookie>;
}

/// A cookie the server sent that was not accepted. No value is kept, since cookie values are secret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefusedCookie {
    /// Empty when the server sends a nameless cookie.
    pub name: String,
    pub reason: String,
}
