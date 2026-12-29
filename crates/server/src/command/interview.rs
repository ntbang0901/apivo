//! What `setup` asks when someone is at the terminal. Every answer is checked as it is typed, so a
//! mistake does not send them back to the start.

use std::net::{IpAddr, SocketAddr};

use super::{
    Options,
    ask::{hidden, line, say},
};
use crate::{
    account::{self, password},
    config::TlsMode,
    door::error::Trouble,
};

const PORT: u16 = 8443;

/// What was typed as the address, made into the URL others use. A bare host gets the scheme, and
/// the server's own port unless a proxy stands in front.
fn address(typed: &str, proxied: bool) -> Result<String, String> {
    let typed = typed.trim();
    let (had_scheme, rest) = match typed.split_once("://") {
        Some((scheme, rest)) if scheme.eq_ignore_ascii_case("https") => (true, rest),
        Some(_) => return Err("The address must start with https://".into()),
        None => (false, typed),
    };
    let rest = rest.trim_end_matches('/');
    let host = rest.split('/').next().unwrap_or_default();
    if host.is_empty() || rest.contains(char::is_whitespace) || rest.contains(['?', '#', '@', '&'])
    {
        return Err("Type a host name or an IP address, for example 203.0.113.5".into());
    }
    // A bare IPv6 address needs brackets to be told apart from a port.
    let rest = match rest.parse::<std::net::Ipv6Addr>() {
        Ok(_) => format!("[{rest}]"),
        Err(_) => rest.to_owned(),
    };
    let has_port = match rest.strip_prefix('[') {
        Some(inside) => inside.contains("]:"),
        None => host.contains(':'),
    };
    let port = match had_scheme || has_port || proxied {
        true => String::new(),
        false => format!(":{PORT}"),
    };
    Ok(format!("https://{rest}{port}"))
}

/// Where to listen when the address is for other machines: this machine alone would not be reached.
fn listen_for(address: &str) -> Option<SocketAddr> {
    let rest = address.strip_prefix("https://")?;
    let authority = rest.split('/').next().unwrap_or_default();
    let (host, port) = match authority.strip_prefix('[') {
        Some(inside) => {
            let (host, after) = inside.split_once(']')?;
            (host, after.strip_prefix(':'))
        }
        None => match authority.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (authority, None),
        },
    };
    let ip = host.parse::<IpAddr>().ok();
    if host.eq_ignore_ascii_case("localhost") || ip.is_some_and(|ip| ip.is_loopback()) {
        return None;
    }
    let port = port.and_then(|port| port.parse().ok()).unwrap_or(PORT);
    Some(SocketAddr::from(([0, 0, 0, 0], port)))
}

/// Fills in what the flags left out.
pub async fn interview(options: &mut Options, has_settings: bool) -> Result<(), Trouble> {
    say(&format!(
        "Setting up a new apivo server in {}.\n",
        options.data.display()
    ));
    let proxied = options.tls == Some(TlsMode::Proxy);
    if !has_settings && options.address.is_none() {
        say(
            "\nThe address your team will use to reach this server, for example \
             203.0.113.5 or https://apivo.example.com\n",
        );
        options.address = Some(loop {
            match address(&line("Address: ").await?, proxied) {
                Ok(address) => break address,
                Err(why) => say(&format!("{why}\n")),
            }
        });
        if let Some(address) = &options.address {
            say(&format!("Others will reach the server at {address}\n"));
        }
    }
    if !has_settings && options.listen.is_none() && !proxied {
        options.listen = options.address.as_deref().and_then(listen_for);
    }
    if options.login.is_empty() {
        say("\nYour own account, the owner of this server.\n");
        options.login = loop {
            let typed = line("Username: ").await?;
            let length = account::normal_login(&typed).chars().count();
            match (1..=100).contains(&length) {
                true => break typed.trim().to_owned(),
                false => say("The username must be 1 to 100 characters\n"),
            }
        };
    }
    let login = account::normal_login(&options.login);
    options.password = loop {
        let first = hidden("Password (at least 12 characters, not shown): ").await?;
        if let Err(why) = password::check_policy("password", &first, &login) {
            say(&format!("{why}\n"));
            continue;
        }
        if hidden("Type the password again: ").await? == first {
            break first;
        }
        say("The two passwords differ. Try again.\n");
    };
    say("\n");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_people_type_becomes_the_address_others_use() {
        let made = |typed| address(typed, false).unwrap();
        assert_eq!(made(" 203.0.113.5 "), "https://203.0.113.5:8443");
        assert_eq!(made("example.com:9000"), "https://example.com:9000");
        assert_eq!(made("HTTPS://example.com/"), "https://example.com");
        assert_eq!(made("2001:db8::1"), "https://[2001:db8::1]:8443");
        assert_eq!(made("[2001:db8::1]:9000"), "https://[2001:db8::1]:9000");
        assert_eq!(address("example.com", true).unwrap(), "https://example.com");
        for wrong in [
            "",
            "http://example.com",
            "my server",
            "https://",
            "a.test?x=1",
        ] {
            assert!(address(wrong, false).is_err(), "{wrong:?}");
        }
    }

    #[test]
    fn an_address_for_others_opens_the_server_to_them() {
        let port = |address| listen_for(address).map(|listen| listen.to_string());
        assert_eq!(
            port("https://203.0.113.5:9000"),
            Some("0.0.0.0:9000".into())
        );
        assert_eq!(port("https://example.com"), Some("0.0.0.0:8443".into()));
        assert_eq!(port("https://127.0.0.1:8443"), None);
        assert_eq!(port("https://localhost:8443"), None);
        assert_eq!(port("https://[::1]:8443"), None);
    }
}
