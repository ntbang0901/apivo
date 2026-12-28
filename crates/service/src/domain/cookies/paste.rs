//! Cookies pasted from browser tools or documentation: a `Cookie` or `Set-Cookie` header.

use s1post_cookies::Jar;

use super::{
    everything,
    view::{CookieDraft, CookieField, CookieProblem, domain},
};

const ATTRIBUTES: [&str; 7] = [
    "path", "domain", "expires", "max-age", "secure", "httponly", "samesite",
];

pub(super) fn read(text: &str, host: &str, now: i64) -> Result<Vec<CookieDraft>, CookieProblem> {
    let lines: Vec<(usize, &str)> = text
        .lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .collect();
    if lines.is_empty() {
        return Err(CookieProblem::new(
            CookieField::Text,
            "there is nothing to add yet",
        ));
    }
    let many = lines.len() > 1;
    let mut found = vec![];
    for (at, line) in lines {
        let read = one(line, host, now).map_err(|mut problem| {
            if many && problem.field == CookieField::Text {
                problem.message = format!("line {}: {}", at + 1, problem.message);
            }
            problem
        })?;
        found.extend(read);
    }
    Ok(found)
}

fn one(line: &str, host: &str, now: i64) -> Result<Vec<CookieDraft>, CookieProblem> {
    let (label, rest) = line.split_once(':').unwrap_or(("", line));
    let label = label.trim().to_ascii_lowercase();
    match label.as_str() {
        "set-cookie" => Ok(vec![set_cookie(rest, host, now)?]),
        "cookie" => pairs(rest, host),
        _ if has_attributes(line) => Ok(vec![set_cookie(line, host, now)?]),
        _ => pairs(line, host),
    }
}

fn has_attributes(text: &str) -> bool {
    text.split(';').skip(1).any(|part| {
        let name = part.split('=').next().unwrap_or_default();
        ATTRIBUTES.contains(&name.trim().to_ascii_lowercase().as_str())
    })
}

/// Goes through an empty jar to read it as if the server had sent it.
fn set_cookie(text: &str, host: &str, now: i64) -> Result<CookieDraft, CookieProblem> {
    let domains = text.split(';').skip(1).filter_map(|part| {
        let (name, value) = part.split_once('=')?;
        let named = name.trim().eq_ignore_ascii_case("domain") && !value.trim().is_empty();
        named.then_some(value)
    });
    let own = domains.last();
    let url = CookieDraft {
        domain: match host.trim() {
            "" => domain(own.unwrap_or_default())?,
            host => domain(host)?,
        },
        ..CookieDraft::default()
    }
    .url();
    let jar = Jar::new();
    jar.set_at(&url, text.trim(), now)
        .map_err(|error| CookieProblem::new(CookieField::Text, error.to_string()))?;
    let cookie = everything(&jar).pop().ok_or_else(|| {
        CookieProblem::new(
            CookieField::Text,
            "this cookie has expired, so setting it deletes it right away",
        )
    })?;
    Ok(cookie.cookie)
}

fn pairs(text: &str, host: &str) -> Result<Vec<CookieDraft>, CookieProblem> {
    let host = domain(host)?;
    let parts = text.split(';').filter(|part| !part.trim().is_empty());
    let cookies = parts.map(|part| {
        let (name, value) = part.split_once('=').ok_or_else(|| {
            let part = part.trim();
            let shown: String = part.chars().take(20).collect();
            CookieProblem::new(
                CookieField::Text,
                format!("\"{shown}\" is not in name=value form"),
            )
        })?;
        let cookie = CookieDraft {
            name: name.into(),
            value: value.into(),
            domain: host.clone(),
            host_only: true,
            ..CookieDraft::default()
        };
        cookie.checked(false).map_err(|problem| CookieProblem {
            field: CookieField::Text,
            ..problem
        })
    });
    cookies.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cookie_header_becomes_one_cookie_per_pair() {
        for text in ["Cookie: a=1; b=x=y;", " a=1;b=x=y"] {
            let cookies = read(text, "Shop.Example", 1000).unwrap();
            let shown: Vec<_> = cookies.iter().map(|c| (&*c.name, &*c.value)).collect();
            assert_eq!(shown, [("a", "1"), ("b", "x=y")]);
            assert_eq!(cookies[0].domain, "shop.example");
            assert!(cookies[0].host_only);
            assert_eq!(cookies[0].path, "/");
        }
    }

    #[test]
    fn set_cookie_lines_keep_their_rules() {
        let text =
            "set-cookie: sid=1; Domain=.a.test; Path=/x; Max-Age=60; HttpOnly\n\nb=2; SameSite=Lax";
        let cookies = read(text, "www.a.test", 1000).unwrap();
        assert_eq!(cookies[0].domain, "a.test");
        assert!(!cookies[0].host_only && cookies[0].http_only);
        assert_eq!(cookies[0].expires, Some(1_060_000));
        assert_eq!(cookies[1].domain, "www.a.test");
        assert_eq!(cookies[1].same_site.as_deref(), Some("lax"));
        assert_eq!(
            read("a=1; Domain=b.test", "", 0).unwrap()[0].domain,
            "b.test"
        );
    }

    #[test]
    fn mistakes_point_at_the_right_box() {
        let wrong = |text: &str, host: &str| read(text, host, 1000).unwrap_err();
        assert_eq!(wrong("  ", "a.test").field, CookieField::Text);
        assert_eq!(wrong("a=1", "").field, CookieField::Domain);
        assert_eq!(wrong("a=1", "https://a.test/x").field, CookieField::Domain);
        assert_eq!(wrong("a=1", "a.test:8080").field, CookieField::Domain);
        assert!(wrong("a=1\nchữ", "a.test").message.starts_with("line 2"));
        // Blank lines count too, so line numbers match the pasted field.
        assert!(wrong("a=1\n\nchữ", "a.test").message.starts_with("line 3"));
        assert_eq!(
            wrong("a=1; Domain=b.test", "a.test").field,
            CookieField::Text
        );
        assert!(
            wrong("a=1; Max-Age=0", "a.test")
                .message
                .contains("expired")
        );
    }
}
