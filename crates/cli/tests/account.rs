//! `apivo login`, `whoami` and `logout` against a real sync server.

mod support;

use apivo_server::testing::{Person, TestServer, WORKSPACE};
use serde_json::{Value, json};
use support::{Place, Ran, feed};

fn link(server: &TestServer) -> String {
    format!(
        "apivo://server?at=https://{}&cert={}",
        server.address, server.pin
    )
}

/// A command with its own vault, so nothing of the machine running the tests is touched.
fn command(place: &Place, args: &[&str], envs: &[(&str, &str)]) -> std::process::Command {
    let mut command = place.command(args);
    command.env("APIVO_DATA", place.path("data"));
    command.envs(envs.iter().copied());
    command
}

fn run(place: &Place, args: &[&str], envs: &[(&str, &str)]) -> Ran {
    command(place, args, envs).output().unwrap().into()
}

fn sign_in_with(place: &Place, server: &TestServer, key: &str) -> Ran {
    let args = ["login", &link(server), "--with-api-key"];
    feed(command(place, &args, &[]), format!("{key}\n").as_bytes())
}

async fn confirmed(who: &Person) {
    let body = json!({ "password": who.password });
    let (status, body) = who.call("POST", "/me/confirm", body).await;
    assert_eq!(status, 200, "{body}");
}

/// A new API key of the owner: its token and id.
async fn key(server: &TestServer, name: &str, limits: Value) -> (String, String) {
    confirmed(&server.owner).await;
    let new = json!({ "name": name, "limits": limits, "days": 30 });
    let (status, made) = server.owner.call("POST", "/keys", new).await;
    assert_eq!(status, 200, "{made}");
    let text = |value: &Value| value.as_str().unwrap().to_owned();
    (text(&made["token"]), text(&made["key"]["id"]))
}

fn never_shows(ran: &Ran, secret: &str) {
    assert!(!ran.out.contains(secret), "{ran:?}");
    assert!(!ran.err.contains(secret), "{ran:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_read_only_key_signs_in_reads_cannot_write_and_stops_once_revoked() {
    let server = TestServer::start().await;
    let place = Place::new();
    let limits = json!({ "acts": "read", "workspace": WORKSPACE });
    let (token, id) = key(&server, "ci reader", limits).await;

    let ran = sign_in_with(&place, &server, &token).exits(0);
    assert!(
        ran.out.contains("with the API key \"ci reader\""),
        "{ran:?}"
    );
    never_shows(&ran, &token);

    let ran = run(&place, &["whoami", "--json"], &[]).exits(0);
    never_shows(&ran, &token);
    let told = ran.json();
    assert_eq!(told["server"], format!("https://{}/", server.address));
    assert_eq!(told["account"]["login"], "an");
    assert_eq!(told["role"], "owner");
    assert_eq!(told["credential"]["kind"], "key");
    assert_eq!(told["credential"]["source"], "login");
    assert_eq!(told["credential"]["limits"]["acts"], "read");
    assert_eq!(told["credential"]["limits"]["workspace"], WORKSPACE);
    let text = run(&place, &["whoami"], &[]).exits(0);
    assert!(
        text.out.contains("API key \"ci reader\" from apivo login"),
        "{text:?}"
    );
    assert!(text.out.contains("acts read"), "{text:?}");

    let reader = server.owner.with(&token);
    let (status, seen) = reader.get("/workspaces").await;
    assert_eq!(status, 200, "{seen}");
    let path = format!("/workspaces/{WORKSPACE}");
    let (status, refused) = reader.call("PATCH", &path, json!({ "name": "Mine" })).await;
    assert_eq!(status, 403, "{refused}");

    let (status, body) = server
        .owner
        .call("DELETE", &format!("/keys/{id}"), Value::Null)
        .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(reader.get("/workspaces").await.0, 401);
    let ran = run(&place, &["whoami"], &[]).exits(1);
    assert!(
        ran.err.contains("did not accept the key from apivo login"),
        "{ran:?}"
    );
    never_shows(&ran, &token);

    let ran = run(&place, &["logout"], &[]).exits(0);
    assert!(ran.out.contains("still works on the server"), "{ran:?}");
    let ran = run(&place, &["whoami"], &[]).exits(2);
    assert!(ran.err.contains("apivo login"), "{ran:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_flag_beats_the_variable_and_the_variable_beats_the_saved_sign_in() {
    let server = TestServer::start().await;
    let place = Place::new();
    let flag = key(&server, "from the flag", json!({})).await.0;
    let variable = key(&server, "from the variable", json!({})).await.0;
    let saved = key(&server, "saved", json!({})).await.0;
    let told = |args: &[&str], envs: &[(&str, &str)]| {
        let ran = run(&place, args, envs).exits(0);
        for secret in [&flag, &variable, &saved] {
            never_shows(&ran, secret);
        }
        let told = ran.json();
        let text = |value: &Value| value.as_str().unwrap().to_owned();
        (
            text(&told["credential"]["name"]),
            text(&told["credential"]["source"]),
        )
    };
    let is = |name: &str, source: &str| (name.to_owned(), source.to_owned());
    let invite = link(&server);
    let both = [
        ("APIVO_TOKEN", variable.as_str()),
        ("APIVO_SERVER", invite.as_str()),
    ];

    // Nothing saved yet: a key from outside works with the server named beside it.
    assert_eq!(
        told(&["whoami", "--json"], &both),
        is("from the variable", "environment")
    );
    let ran = run(&place, &["whoami"], &[("APIVO_TOKEN", &variable)]).exits(2);
    assert!(ran.err.contains("APIVO_SERVER"), "{ran:?}");

    sign_in_with(&place, &server, &saved).exits(0);
    assert_eq!(told(&["whoami", "--json"], &[]), is("saved", "login"));
    assert_eq!(
        told(&["whoami", "--json"], &both[..1]),
        is("from the variable", "environment")
    );
    assert_eq!(
        told(&["whoami", "--json", "--api-key", &flag], &both),
        is("from the flag", "flag")
    );

    // A wrong key is an error of its own; the saved sign-in does not stand in for it.
    let ran = run(&place, &["whoami"], &[("APIVO_TOKEN", "s1k_wrong")]).exits(1);
    assert!(
        ran.err.contains("did not accept the key from APIVO_TOKEN"),
        "{ran:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn without_a_terminal_nothing_is_asked_and_the_way_out_is_named() {
    let server = TestServer::start().await;
    let place = Place::new();
    let ran = run(&place, &["login", &link(&server)], &[]).exits(2);
    assert!(ran.err.contains("--with-api-key"), "{ran:?}");
    assert!(ran.err.contains("APIVO_TOKEN"), "{ran:?}");
    let ran = run(&place, &["login"], &[]).exits(2);
    assert!(ran.err.contains("APIVO_SERVER"), "{ran:?}");
    let ran = run(&place, &["login", &link(&server), "--with-api-key"], &[]).exits(2);
    assert!(ran.err.contains("stdin"), "{ran:?}");
    let ran = run(&place, &["logout"], &[]).exits(0);
    assert!(ran.err.contains("Not signed in"), "{ran:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_self_signed_server_is_only_trusted_through_its_invite_link() {
    let server = TestServer::start().await;
    let place = Place::new();
    let (token, _) = key(&server, "ci", json!({})).await;
    let address = format!("https://{}", server.address);
    let ran = feed(
        command(&place, &["login", &address, "--with-api-key"], &[]),
        token.as_bytes(),
    )
    .exits(1);
    assert!(ran.err.contains("invite link"), "{ran:?}");
    never_shows(&ran, &token);

    let given = format!("--with-api-key={token}");
    let ran = run(&place, &["login", &link(&server), &given], &[]).exits(0);
    assert!(ran.err.contains("shell history"), "{ran:?}");
    never_shows(&ran, &token);
    // The fingerprint was saved, so the address alone is enough from now on.
    run(&place, &["whoami", "--server", &address], &[]).exits(0);
}

/// The prompts only show at a real terminal.
#[cfg(target_os = "macos")]
mod typed {
    use std::time::Duration;

    use apivo_server::testing::two_factor_code;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;

    const SCRIPT: &str = r#"
set timeout 20
spawn -noecho $env(PROGRAM) login $env(LINK)
expect {
    "Username: " { send -- "$env(LOGIN)\r" }
    timeout { exit 90 }
}
expect {
    "Password: " { send -- "$env(PASSWORD)\r" }
    timeout { exit 91 }
}
if {[info exists env(CODE)]} {
    expect {
        "Two-factor code: " { send -- "$env(CODE)\r" }
        timeout { exit 92 }
    }
}
expect {
    eof {}
    timeout { exit 93 }
}
exit [lindex [wait] 3]
"#;

    /// Types the answers as a person would. Everything on the screen comes back.
    fn typing(place: &Place, server: &TestServer, password: &str, code: Option<&str>) -> Ran {
        let mut command = std::process::Command::new("/usr/bin/expect");
        command
            .args(["-c", SCRIPT])
            .current_dir(place.dir.path())
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", place.dir.path())
            .env("APIVO_DATA", place.path("data"))
            .env("PROGRAM", env!("CARGO_BIN_EXE_apivo"))
            .env("LINK", link(server))
            .env("LOGIN", &server.owner.login)
            .env("PASSWORD", password)
            .stdin(std::process::Stdio::null());
        if let Some(code) = code {
            command.env("CODE", code);
        }
        command.output().unwrap().into()
    }

    async fn sessions(server: &TestServer) -> Vec<String> {
        let (status, listed) = server.owner.get("/sessions").await;
        assert_eq!(status, 200, "{listed}");
        let listed = listed.as_array().unwrap().iter();
        listed
            .map(|one| one["name"].as_str().unwrap().to_owned())
            .collect()
    }

    const OPENED: &str = r#"
set timeout 20
spawn -noecho $env(PROGRAM) login $env(ADDRESS)
expect {
    "Sign in in your browser" {}
    timeout { exit 90 }
}
expect {
    eof {}
    timeout { exit 93 }
}
exit [lindex [wait] 3]
"#;

    /// Stands in for the web browser: it only writes down the address it was asked to show.
    fn a_browser(place: &Place) -> std::path::PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let path = place.path("browser");
        std::fs::write(&path, "#!/bin/sh\nprintf '%s' \"$1\" > \"$HOME/opened\"\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    async fn opened(place: &Place) -> url::Url {
        for _ in 0..200 {
            if let Ok(text) = std::fs::read_to_string(place.path("opened"))
                && let Ok(url) = url::Url::parse(&text)
            {
                return url;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("no address was opened");
    }

    /// Fills in the server's page and follows it back to the program, as a browser would.
    async fn sign_in_on(server: &TestServer, page: &url::Url) {
        let mut form: Vec<(String, String)> = page.query_pairs().into_owned().collect();
        form.push(("login".into(), server.owner.login.clone()));
        form.push(("password".into(), server.owner.password.clone()));
        let body = url::form_urlencoded::Serializer::new(String::new())
            .extend_pairs(&form)
            .finish();
        let headers = [("content-type", "application/x-www-form-urlencoded")];
        let client = server.anonymous().client;
        let reply = client
            .send("POST", "/sign-in", &headers, body.into_bytes())
            .await
            .unwrap();
        assert_eq!(reply.status, 303);
        let back = url::Url::parse(reply.headers["location"].to_str().unwrap()).unwrap();
        let local = format!("127.0.0.1:{}", back.port().unwrap());
        let mut stream = tokio::net::TcpStream::connect(&local).await.unwrap();
        let request = format!("GET /?{} HTTP/1.1\r\n\r\n", back.query().unwrap());
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).await.unwrap();
        assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_trusted_certificate_signs_in_through_the_browser() {
        let (server, authority) = TestServer::start_trusted().await;
        let place = Place::new();
        let mut command = std::process::Command::new("/usr/bin/expect");
        command
            .args(["-c", OPENED])
            .current_dir(place.dir.path())
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", place.dir.path())
            .env("APIVO_DATA", place.path("data"))
            .env("SSL_CERT_FILE", authority.file())
            .env("BROWSER", a_browser(&place))
            .env("PROGRAM", env!("CARGO_BIN_EXE_apivo"))
            .env("ADDRESS", format!("https://{}", server.address))
            .stdin(std::process::Stdio::null());
        let running = tokio::task::spawn_blocking(move || Ran::from(command.output().unwrap()));
        let page = opened(&place).await;
        assert_eq!(page.path(), "/sign-in");
        assert!(page.query().unwrap().contains("client=cli"), "{page}");
        sign_in_on(&server, &page).await;
        let ran = running.await.unwrap().exits(0);
        assert!(ran.out.contains("Signed in to https://"), "{ran:?}");
        never_shows(&ran, &server.owner.password);
        let trusted = authority.file();
        let envs = [("SSL_CERT_FILE", trusted.to_str().unwrap())];
        let told = run(&place, &["whoami", "--json"], &envs).exits(0).json();
        assert_eq!(told["credential"]["kind"], "session");
        assert_eq!(told["account"]["login"], "an");
    }

    const ASKED_HERE: &str = r#"
set timeout 20
spawn -noecho $env(PROGRAM) login $env(ADDRESS) --no-browser
expect {
    "Username: " { send -- "$env(LOGIN)\r" }
    timeout { exit 90 }
}
expect {
    "Password: " { send -- "$env(PASSWORD)\r" }
    timeout { exit 91 }
}
expect {
    eof {}
    timeout { exit 93 }
}
exit [lindex [wait] 3]
"#;

    /// On a machine where the browser could not reach this program, the terminal does instead.
    #[tokio::test(flavor = "multi_thread")]
    async fn no_browser_asks_at_the_terminal_even_when_the_certificate_is_trusted() {
        let (server, authority) = TestServer::start_trusted().await;
        let place = Place::new();
        let mut command = std::process::Command::new("/usr/bin/expect");
        command
            .args(["-c", ASKED_HERE])
            .current_dir(place.dir.path())
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", place.dir.path())
            .env("APIVO_DATA", place.path("data"))
            .env("SSL_CERT_FILE", authority.file())
            .env("BROWSER", a_browser(&place))
            .env("PROGRAM", env!("CARGO_BIN_EXE_apivo"))
            .env("ADDRESS", format!("https://{}", server.address))
            .env("LOGIN", &server.owner.login)
            .env("PASSWORD", &server.owner.password)
            .stdin(std::process::Stdio::null());
        let running = tokio::task::spawn_blocking(move || Ran::from(command.output().unwrap()));
        let ran = running.await.unwrap().exits(0);
        assert!(ran.out.contains("Signed in to https://"), "{ran:?}");
        never_shows(&ran, &server.owner.password);
        assert!(!place.path("opened").exists(), "a browser was started");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_typed_password_and_code_sign_in_and_sign_out_ends_it_on_the_server() {
        let server = TestServer::start().await;
        let place = Place::new();
        confirmed(&server.owner).await;
        let start = "/me/second-factor/start";
        let (status, setup) = server.owner.call("POST", start, json!({})).await;
        assert_eq!(status, 200, "{setup}");
        let secret = setup["secret"].as_str().unwrap().to_owned();
        let code = json!({ "code": two_factor_code(&secret, server.clock.now()) });
        let confirm = "/me/second-factor/confirm";
        let (status, done) = server.owner.call("POST", confirm, code).await;
        assert_eq!(status, 200, "{done}");
        // A code works once, so the next sign-in needs a later one.
        server.clock.advance(Duration::from_secs(90));

        let password = &server.owner.password;
        let wrong = typing(&place, &server, "-not the password at all", None).exits(1);
        assert!(
            wrong.out.contains("wrong username or password"),
            "{wrong:?}"
        );

        let now = two_factor_code(&secret, server.clock.now());
        let ran = typing(&place, &server, password, Some(&now)).exits(0);
        assert!(ran.out.contains("Signed in to https://"), "{ran:?}");
        never_shows(&ran, password);
        assert_eq!(
            sessions(&server)
                .await
                .iter()
                .filter(|name| name.contains("CLI"))
                .count(),
            1
        );
        let told = run(&place, &["whoami", "--json"], &[]).exits(0).json();
        assert_eq!(told["credential"]["kind"], "session");
        assert_eq!(told["credential"]["source"], "login");

        // Signing in once more takes the place of the first sign-in, here and on the server.
        server.clock.advance(Duration::from_secs(90));
        let later = two_factor_code(&secret, server.clock.now());
        typing(&place, &server, password, Some(&later)).exits(0);
        run(&place, &["whoami"], &[]).exits(0);
        let mine = sessions(&server).await;
        let mine = mine.iter().filter(|name| name.contains("CLI"));
        assert_eq!(mine.count(), 1);

        run(&place, &["logout"], &[]).exits(0);
        assert!(
            sessions(&server)
                .await
                .iter()
                .all(|name| !name.contains("CLI"))
        );
        run(&place, &["whoami"], &[]).exits(2);
    }
}
