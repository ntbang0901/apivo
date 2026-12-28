//! YAML error messages for someone editing a file by hand.

/// `reason` is the library's message, without line and column.
pub(super) fn explain(reason: &str, place: Option<(u64, u64)>) -> String {
    let what = match reason {
        _ if reason.contains("tabs disallowed") || reason.contains("found a tab") => {
            "tabs can't be used for indentation; use spaces"
        }
        _ if reason.starts_with("duplicate mapping key: ") => {
            let key = reason.trim_start_matches("duplicate mapping key: ");
            return located(&format!("the key \"{key}\" appears twice"), place);
        }
        "unclosed quote" => "a quote is never closed",
        "simple key expected ':'" => "a colon is missing after a key",
        _ if reason.contains("did not find expected key")
            || reason.contains("did not find expected '-' indicator") =>
        {
            "the indentation doesn't match the lines around it"
        }
        _ if reason.starts_with("mapping values are not allowed") => {
            "a colon is out of place: check the indentation, or quote a value that holds \": \""
        }
        _ => return unknown(reason, place),
    };
    located(what, place)
}

fn located(what: &str, place: Option<(u64, u64)>) -> String {
    match place {
        Some((line, column)) => format!("{what} (line {line}, column {column})"),
        None => what.to_owned(),
    }
}

/// A file that parses but has the wrong types is not called a syntax error.
fn unknown(reason: &str, place: Option<(u64, u64)>) -> String {
    let is_content = ["invalid ", "missing field", "unknown "]
        .iter()
        .any(|start| reason.starts_with(start));
    let what = if is_content {
        "unexpected content"
    } else {
        "YAML syntax error"
    };
    match place {
        Some((line, column)) => format!("{what} on line {line}, column {column} ({reason})"),
        None => format!("{what} ({reason})"),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use crate::workspace::disk::parse;

    #[test]
    fn mistakes_made_by_hand_are_named_with_their_place() {
        for (text, wanted) in [
            ("name: a\nheaders:\n\t- name: x\n", "tabs can't"),
            ("name: a\n\turl: [\n", "tabs can't"),
            ("name: a\nbody:\n    type: json\n  text: x\n", "indentation"),
            ("headers:\n  - name: a\n   value: b\n", "indentation"),
            ("name: a\nurl http://x\nmethod: GET\n", "a colon is missing"),
            ("body:\n  type json\n  text: a\n", "a colon is out of place"),
            ("name: \"abc\nurl: x\n", "a quote is never closed"),
            ("name: 'abc\nurl: x\n", "a quote is never closed"),
            ("name: a\nname: b\n", "the key \"name\" appears twice"),
            ("name: @x\n", "YAML syntax error on line 1"),
        ] {
            let problem = parse::<Value>(text).unwrap_err();
            let (line, message) = (problem.line.unwrap(), problem.message);
            assert!(message.contains(wanted), "{text:?}: {message}");
            assert!(
                message.contains(&format!("line {line}, column ")),
                "{message}"
            );
        }
    }

    #[test]
    fn a_value_of_the_wrong_type_is_not_called_a_syntax_error() {
        #[derive(Debug, serde::Deserialize)]
        struct Doc {
            #[expect(dead_code, reason = "only there to deserialize a wrong type")]
            port: u16,
        }
        let message = parse::<Doc>("port: abc\n").unwrap_err().message;
        assert!(message.starts_with("unexpected content"), "{message}");
    }
}
