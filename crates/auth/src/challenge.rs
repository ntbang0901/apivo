use s1post_core::Response;

/// One authentication challenge in `WWW-Authenticate`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Challenge {
    /// Lowercase.
    pub scheme: String,
    /// Base64 data right after the scheme name, as in NTLM.
    pub token: Option<String>,
    /// Lowercase names. A quoted value keeps its `\`, because Digest hashes and sends back exactly the
    /// characters the server sent.
    params: Vec<(String, String)>,
}

impl Challenge {
    pub fn get(&self, name: &str) -> Option<&str> {
        let found = self.params.iter().find(|(known, _)| known == name);
        found.map(|(_, value)| value.as_str())
    }
}

/// Every challenge in the order the server sent them, whether on one header line or several.
pub fn challenges(response: &Response) -> Vec<Challenge> {
    let mut found = vec![];
    for header in response.headers.get_all("WWW-Authenticate") {
        parse(header, &mut found);
    }
    found
}

/// Reads leniently: skips whatever has bad syntax and reads on.
fn parse(header: &str, found: &mut Vec<Challenge>) {
    let first = found.len();
    let mut rest = header;
    loop {
        rest = rest.trim_start_matches(|c: char| c == ',' || c.is_whitespace());
        if rest.is_empty() {
            return;
        }
        let end = rest.find(|c: char| c == ',' || c == '=' || c.is_whitespace());
        let (word, after) = rest.split_at(end.unwrap_or(rest.len()));
        let after = after.trim_start();
        if let Some(value) = after.strip_prefix('=') {
            let (value, left) = read_value(value.trim_start());
            if let Some(challenge) = found[first..].last_mut() {
                challenge
                    .params
                    .push((word.to_lowercase(), value.to_string()));
            }
            rest = left;
        } else {
            let (token, left) = read_token(after);
            found.push(Challenge {
                scheme: word.to_lowercase(),
                token: token.map(str::to_string),
                params: vec![],
            });
            rest = left;
        }
    }
}

fn read_value(text: &str) -> (&str, &str) {
    let Some(quoted) = text.strip_prefix('"') else {
        let end = text.find(|c: char| c == ',' || c.is_whitespace());
        return text.split_at(end.unwrap_or(text.len()));
    };
    let mut escaped = false;
    for (at, letter) in quoted.char_indices() {
        match letter {
            '"' if !escaped => return (&quoted[..at], &quoted[at + 1..]),
            _ => escaped = letter == '\\' && !escaped,
        }
    }
    (quoted, "")
}

/// Base64 data is only accepted when the challenge ends right after it, so it is not mistaken for `name=value`.
fn read_token(text: &str) -> (Option<&str>, &str) {
    let is_letter = |c: char| c.is_ascii_alphanumeric() || "-._~+/".contains(c);
    let letters = text.find(|c| !is_letter(c)).unwrap_or(text.len());
    let padding = text[letters..]
        .find(|c| c != '=')
        .map_or(text.len(), |n| letters + n);
    let after = text[padding..].trim_start();
    if letters > 0 && (after.is_empty() || after.starts_with(',')) {
        (Some(&text[..padding]), after)
    } else {
        (None, text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(header: &str) -> Vec<Challenge> {
        let mut found = vec![];
        parse(header, &mut found);
        found
    }

    fn schemes(header: &str) -> Vec<String> {
        read(header).into_iter().map(|c| c.scheme).collect()
    }

    #[test]
    fn splits_challenges_that_share_a_line() {
        let found =
            read(r#"Negotiate, Basic realm="a, b=\"c\"", Digest realm=r , nonce = "n==",stale"#);
        assert_eq!(
            found[0],
            Challenge {
                scheme: "negotiate".into(),
                ..Default::default()
            }
        );
        assert_eq!(found[1].get("realm"), Some(r#"a, b=\"c\""#));
        assert_eq!(found[2].get("realm"), Some("r"));
        assert_eq!(found[2].get("nonce"), Some("n=="));
    }

    #[test]
    fn tells_token_from_parameter() {
        let found = read("NTLM TlRMTVNTUAACAA==, Digest qop=auth");
        assert_eq!(found[0].token.as_deref(), Some("TlRMTVNTUAACAA=="));
        assert_eq!(found[1].token, None);
        assert_eq!(found[1].get("qop"), Some("auth"));
    }

    #[test]
    fn survives_broken_headers() {
        assert!(read("").is_empty());
        assert!(read(" , ,").is_empty());
        assert_eq!(
            read(r#"Digest realm="never closed"#)[0].get("realm"),
            Some("never closed")
        );
        assert_eq!(schemes(r#"realm="no scheme""#), Vec::<String>::new());
        assert_eq!(read("Digest realm=, nonce=n")[0].get("nonce"), Some("n"));
        assert_eq!(
            read(r#"Digest a=b, ="z", nonce=é"#)[0].get("nonce"),
            Some("é")
        );
    }
}
