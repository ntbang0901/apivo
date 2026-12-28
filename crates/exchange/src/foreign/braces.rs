/// Replace each segment between `open` and `close`. When `change` returns `None` the segment stays.
pub(crate) fn rewrite(
    text: &str,
    open: &str,
    close: &str,
    change: &mut dyn FnMut(&str) -> Option<String>,
) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(open) {
        let inside = &rest[start + open.len()..];
        let Some(length) = inside.find(close) else {
            break;
        };
        // `{{ a {{b}}`: the innermost pair is a variable.
        let start = start + inside[..length].rfind(open).map_or(0, |at| at + open.len());
        let inside = &rest[start + open.len()..];
        let length = inside.find(close).unwrap_or(0);
        let end = start + open.len() + length + close.len();
        out.push_str(&rest[..start]);
        match change(&inside[..length]) {
            Some(new) => out.push_str(&new),
            None => out.push_str(&rest[start..end]),
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_asked_for_changes() {
        let change = |text: &str| {
            rewrite(text, "<<", ">>", &mut |name| {
                (name != "giữ").then(|| format!("{{{{{name}}}}}"))
            })
        };
        assert_eq!(change("<<a>>/<<giữ>>/<<b 😀>>"), "{{a}}/<<giữ>>/{{b 😀}}");
        assert_eq!(change("<<a << b>>>"), "<<a {{ b}}>");
        assert_eq!(change("<<dở"), "<<dở");
        assert_eq!(change(">> <<"), ">> <<");
    }
}
