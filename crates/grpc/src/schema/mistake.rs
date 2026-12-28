//! Mistakes in .proto files. The compiler's messages are kept, except the ones that do not tell the user
//! what to do.

pub(super) fn told(text: &str) -> String {
    let better = match text {
        "invalid token" => "this character cannot be used here",
        _ if text.starts_with("expected ") && text.ends_with(", but found 'edition'") => {
            "this file uses editions, which are not supported yet. Use proto3, or ask the server through reflection"
        }
        _ => text,
    };
    better.to_owned()
}
