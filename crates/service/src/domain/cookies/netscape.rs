//! Netscape `cookies.txt`: one cookie per line, seven tab-separated columns.

use std::fmt::Write;

use s1post_cookies::Jar;

use super::{
    SkippedLine,
    view::{CookieDraft, CookieView},
};

/// curl marks HttpOnly cookies this way, although lines starting with # are comments.
const HTTP_ONLY: &str = "#HttpOnly_";

pub(super) fn read(text: &str, now: i64) -> (Vec<CookieDraft>, Vec<SkippedLine>) {
    let (mut cookies, mut skipped) = (vec![], vec![]);
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    for (at, line) in text.lines().enumerate() {
        let comment = line.starts_with('#') && !line.starts_with(HTTP_ONLY);
        if line.trim().is_empty() || comment {
            continue;
        }
        match cookie(line, now) {
            Ok(cookie) => cookies.push(cookie),
            Err(reason) => skipped.push(SkippedLine {
                line: at + 1,
                reason,
            }),
        }
    }
    (cookies, skipped)
}

fn cookie(line: &str, now: i64) -> Result<CookieDraft, String> {
    let (line, http_only) = match line.strip_prefix(HTTP_ONLY) {
        Some(rest) => (rest, true),
        None => (line, false),
    };
    let mut cells = line.splitn(7, '\t');
    let mut next = || cells.next();
    let (Some(domain), Some(subdomains), Some(path), Some(secure), Some(expires), Some(name)) =
        (next(), next(), next(), next(), next(), next())
    else {
        return Err("fewer than seven tab-separated columns".into());
    };
    // The last column is omitted when the value is empty.
    let value = next().unwrap_or_default();
    // Some tools write fractions of a second.
    let expires: f64 = expires
        .trim()
        .parse()
        .map_err(|_| "the expiry column is not a number".to_owned())?;
    let cookie = CookieDraft {
        name: name.into(),
        value: value.into(),
        domain: domain.into(),
        host_only: !subdomains.eq_ignore_ascii_case("true"),
        path: path.into(),
        expires: (expires > 0.0).then(|| (expires as i64).saturating_mul(1000)),
        secure: secure.eq_ignore_ascii_case("true"),
        http_only,
        same_site: None,
    };
    let checked = cookie.checked(false).and_then(|cookie| {
        cookie.put_in(&Jar::new(), now)?;
        Ok(cookie)
    });
    checked.map_err(|problem| problem.message)
}

pub(super) fn write(cookies: &[CookieView]) -> String {
    let flag = |on: bool| if on { "TRUE" } else { "FALSE" };
    let mut text = "# Netscape HTTP Cookie File\n\n".to_owned();
    for CookieView { cookie, .. } in cookies {
        let _ = writeln!(
            text,
            "{}{}{}\t{}\t{}\t{}\t{}\t{}\t{}",
            if cookie.http_only { HTTP_ONLY } else { "" },
            // A leading dot is how this format says "subdomains included".
            if cookie.host_only { "" } else { "." },
            cookie.domain,
            flag(!cookie.host_only),
            cookie.path,
            flag(cookie.secure),
            cookie.expires.unwrap_or(0) / 1000,
            cookie.name,
            cookie.value,
        );
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_keeps_everything_the_format_can_hold() {
        let text = "# Netscape HTTP Cookie File\n\n\
            .a.test\tTRUE\t/\tTRUE\t2000000000\tphiên\tmột hai=3\n\
            #HttpOnly_b.test\tFALSE\t/x\tFALSE\t0\tsid\t\n";
        let (cookies, skipped) = read(text, 1000);
        assert_eq!(skipped, []);
        assert_eq!(cookies[0].domain, "a.test");
        assert!(!cookies[0].host_only && cookies[0].secure && !cookies[0].http_only);
        assert_eq!(cookies[0].expires, Some(2_000_000_000_000));
        assert_eq!(cookies[0].value, "một hai=3");
        assert!(cookies[1].host_only && cookies[1].http_only);
        assert_eq!(cookies[1].expires, None);
        let saved = cookies
            .into_iter()
            .map(|cookie| CookieView { cookie, created: 0 });
        assert_eq!(write(&saved.collect::<Vec<_>>()), text);
    }

    #[test]
    fn broken_lines_are_told_apart_from_good_ones() {
        let text = "\u{feff}# chú thích\r\na.test TRUE / FALSE 0 a 1\r\na.test\tFALSE\t/\tFALSE\tmai\ta\t1\r\n\
            a.test\tFALSE\t/\tFALSE\t5\tcu\t1\r\n\tFALSE\t/\tFALSE\t0\ta\t1\r\n\
            a.test\tFALSE\t/\tFALSE\t1999999999.5\ttot\t1\r\na.test\tFALSE\t/\tFALSE\t0\ttrong";
        let (cookies, skipped) = read(text, 1000);
        let names: Vec<&str> = cookies.iter().map(|cookie| cookie.name.as_str()).collect();
        assert_eq!(names, ["tot", "trong"]);
        assert_eq!(cookies[0].value, "1");
        let lines: Vec<usize> = skipped.iter().map(|skipped| skipped.line).collect();
        assert_eq!(lines, [2, 3, 4, 5]);
        assert!(skipped[2].reason.contains("past"));
    }
}
