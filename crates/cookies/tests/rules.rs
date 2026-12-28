mod common;

use std::time::{Duration, Instant};

use common::{NOW, url};
use s1post_cookies::{Cookie, CookieError, Jar};
use s1post_core::CookieStore;

fn names(cookies: &[Cookie]) -> Vec<&str> {
    cookies.iter().map(|c| c.name.as_str()).collect()
}

fn header(jar: &Jar, to: &str) -> Option<String> {
    jar.header_for_at(&url(to), NOW)
}

#[test]
fn set_returns_every_field() {
    let jar = Jar::new();
    let cookie = jar
        .set_at(
            &url("https://a.example.com/x/y"),
            "sid=1; Domain=.Example.com; Max-Age=60; Secure; HttpOnly; SameSite=STRICT",
            NOW,
        )
        .unwrap();
    let want = Cookie {
        name: "sid".into(),
        value: "1".into(),
        domain: "example.com".into(),
        host_only: false,
        path: "/x".into(),
        expires: Some(NOW + 60),
        max_age: Some(60),
        secure: true,
        http_only: true,
        same_site: Some("strict".into()),
        created: NOW,
    };
    assert_eq!(cookie, want);
    assert_eq!(jar.all_at(NOW), [want]);
}

#[test]
fn a_cookie_given_in_parts_is_not_read_as_text() {
    let jar = Jar::new();
    let u = url("http://h.com/a/b");
    let cookie = |name: &str, value: &str| Cookie {
        name: name.into(),
        value: value.into(),
        domain: String::new(),
        host_only: false,
        path: String::new(),
        expires: None,
        max_age: None,
        secure: false,
        http_only: false,
        same_site: None,
        created: 0,
    };
    let saved = jar.put(&u, cookie("a", "x;y; Path=/z")).unwrap();
    assert_eq!((saved.path.as_str(), saved.host_only), ("/a", true));
    let copied = Cookie {
        domain: "h.com".into(),
        host_only: true,
        max_age: Some(100),
        ..cookie("b", " 1=2 ")
    };
    let saved = jar.put(&u, copied).unwrap();
    assert!(saved.host_only);
    assert!(saved.expires.is_some());
    let sent = jar.header_for(&u).unwrap();
    assert_eq!(sent, "a=x;y; Path=/z; b= 1=2 ");

    let gone = Cookie {
        max_age: Some(0),
        ..cookie("b", "")
    };
    jar.put(&u, gone).unwrap();
    assert_eq!(names(&jar.matching(&u)), ["a"]);
    for bad in [
        cookie("a\r\nX", "1"),
        cookie("a", "1\nX: 1"),
        cookie("", ""),
    ] {
        assert!(jar.put(&u, bad).is_err());
    }
}

#[test]
fn cookie_expires_exactly_at_its_time() {
    let jar = Jar::new();
    let u = url("http://h.com/");
    jar.set_at(&u, "a=1; Max-Age=10", NOW).unwrap();
    assert_eq!(jar.matching_at(&u, NOW + 9).len(), 1);
    assert!(jar.matching_at(&u, NOW + 10).is_empty());
    assert!(jar.all_at(NOW + 10).is_empty());
}

/// With a whole-second clock this cookie would die up to a second early, depending on when it runs.
#[test]
fn short_lived_cookies_last_their_full_age() {
    let u = url("http://h.com/");
    let jars: Vec<Jar> = (0..10)
        .map(|_| {
            let jar = Jar::new();
            jar.set(&u, "a=1; Max-Age=1").unwrap();
            std::thread::sleep(Duration::from_millis(97));
            let kept = jar.matching(&u).len();
            assert_eq!(kept, 1, "the cookie was lost before expiry");
            jar
        })
        .collect();
    std::thread::sleep(Duration::from_millis(1000));
    assert!(jars.iter().all(|jar| jar.matching(&u).is_empty()));
}

/// The whole list is stored in one go, so it must give the same result as storing one by one.
#[test]
fn cookies_of_one_response_act_in_order() {
    let (jar, u) = (Jar::new(), url("http://h.com/"));
    let list = [
        "a=1",
        "b=1",
        "a=2",
        "b=; Max-Age=0",
        "c=\u{1}",
        "c=1",
        "b=2",
    ];
    let refused = jar.store(&u, &list.map(String::from));
    assert_eq!(refused.len(), 1);
    assert_eq!(jar.header_for(&u).unwrap(), "a=2; c=1; b=2");
    assert!(jar.store(&u, &["a=; Max-Age=0".into()]).is_empty());
    assert_eq!(jar.header_for(&u).unwrap(), "c=1; b=2");
}

/// Sweeping the jar for each cookie freezes the machine with many cookies, and the request time limit
/// cannot interrupt during that time.
#[test]
fn a_flood_of_cookies_is_stored_quickly() {
    let time_for = |count: usize| {
        let (jar, u) = (Jar::new(), url("http://h.com/"));
        let list: Vec<String> = (0..count).map(|n| format!("c{n}=v")).collect();
        let start = Instant::now();
        assert!(jar.store(&u, &list).is_empty());
        let again = Jar::from_json(&jar.to_json().to_string()).unwrap();
        assert_eq!(again.all().len(), count);
        start.elapsed()
    };
    // Sweeping the whole jar would be 64 times. Comparing two sizes keeps a slow or busy machine from failing the test.
    let (few, many) = (time_for(2_000), time_for(16_000));
    assert!(many < few * 24, "{few:?} then {many:?}");
}

#[test]
fn refreshing_max_age_counts_from_the_refresh() {
    let jar = Jar::new();
    let u = url("http://h.com/");
    jar.set_at(&u, "a=1; Max-Age=100", NOW).unwrap();
    let again = jar.set_at(&u, "a=2; Max-Age=100", NOW + 90).unwrap();
    assert_eq!(again.created, NOW);
    assert_eq!(jar.matching_at(&u, NOW + 150)[0].value, "2");
}

#[test]
fn overwriting_keeps_position_but_deleting_loses_it() {
    let jar = Jar::new();
    let u = url("http://h.com/");
    for (at, text) in ["a=1", "b=1", "a=2"].iter().enumerate() {
        jar.set_at(&u, text, NOW + at as i64).unwrap();
    }
    assert_eq!(jar.header_for_at(&u, NOW + 5).unwrap(), "a=2; b=1");
    jar.set_at(&u, "a=; Max-Age=0", NOW + 6).unwrap();
    jar.set_at(&u, "a=3", NOW + 7).unwrap();
    assert_eq!(jar.header_for_at(&u, NOW + 8).unwrap(), "b=1; a=3");
}

#[test]
fn expired_cookie_does_not_give_its_creation_time_to_a_new_one() {
    let jar = Jar::new();
    let u = url("http://h.com/");
    jar.set_at(&u, "a=1; Max-Age=5", NOW).unwrap();
    assert_eq!(jar.set_at(&u, "a=2", NOW + 6).unwrap().created, NOW + 6);
}

#[test]
fn longer_path_goes_first_then_older() {
    let jar = Jar::new();
    let u = url("http://h.com/a/b/c");
    for text in [
        "one=1; Path=/",
        "two=1; Path=/a/b",
        "three=1; Path=/a",
        "four=1; Path=/a/b",
    ] {
        jar.set_at(&u, text, NOW).unwrap();
    }
    assert_eq!(
        names(&jar.matching_at(&u, NOW)),
        ["two", "four", "three", "one"]
    );
}

#[test]
fn secure_cookie_needs_tls_or_this_machine() {
    for (target, sent) in [
        ("https://h.com/", true),
        ("wss://h.com/", true),
        ("http://h.com/", false),
        ("ws://h.com/", false),
        ("http://localhost/", true),
        ("http://app.localhost/", true),
        ("http://127.0.0.1/", true),
        ("http://[::1]/", true),
        ("http://10.0.0.1/", false),
        ("http://notlocalhost/", false),
    ] {
        let jar = Jar::new();
        jar.set_at(&url(target), "a=1; Secure", NOW).unwrap();
        assert_eq!(header(&jar, target).is_some(), sent, "{target}");
    }
}

#[test]
fn public_suffixes_are_refused() {
    for (host, domain) in [
        ("a.co.uk", "co.uk"),
        ("shop.com.vn", "com.vn"),
        ("shop.vn", "vn"),
        ("me.github.io", "github.io"),
        ("a.b.kobe.jp", "b.kobe.jp"),
        ("a.b.kobe.jp", "kobe.jp"),
        ("a.corp", "corp"),
    ] {
        let jar = Jar::new();
        let result = jar.set_at(
            &url(&format!("http://{host}/")),
            &format!("a=1; Domain={domain}"),
            NOW,
        );
        assert!(
            matches!(result, Err(CookieError::Rejected(_))),
            "{host} {domain}: {result:?}"
        );
        assert!(jar.all_at(NOW).is_empty());
    }
}

#[test]
fn registrable_domains_are_accepted() {
    for (host, domain) in [
        ("a.shop.com.vn", "shop.com.vn"),
        ("a.city.kobe.jp", "city.kobe.jp"),
        ("a.corp.internal", "corp.internal"),
    ] {
        let jar = Jar::new();
        let cookie = jar
            .set_at(
                &url(&format!("http://{host}/")),
                &format!("a=1; Domain={domain}"),
                NOW,
            )
            .unwrap();
        assert!(!cookie.host_only);
        assert!(
            header(&jar, &format!("http://z.{domain}/")).is_some(),
            "{domain}"
        );
    }
}

#[test]
fn host_that_is_a_public_suffix_gets_a_host_only_cookie() {
    let jar = Jar::new();
    let cookie = jar
        .set_at(&url("http://github.io/"), "a=1; Domain=github.io", NOW)
        .unwrap();
    assert!(cookie.host_only);
    assert_eq!(header(&jar, "http://me.github.io/"), None);
}

#[test]
fn unrelated_domain_is_refused() {
    let jar = Jar::new();
    for domain in ["other.com", "xample.com", "b.a.example.com", "example.com."] {
        let result = jar.set_at(
            &url("http://a.example.com/"),
            &format!("a=1; Domain={domain}"),
            NOW,
        );
        assert!(
            matches!(result, Err(CookieError::Rejected(_))),
            "{domain}: {result:?}"
        );
    }
}

#[test]
fn domain_match_needs_a_dot_boundary() {
    let jar = Jar::new();
    jar.set_at(&url("http://example.com/"), "a=1; Domain=example.com", NOW)
        .unwrap();
    assert!(header(&jar, "http://b.example.com/").is_some());
    assert!(header(&jar, "http://B.EXAMPLE.com/").is_some());
    assert_eq!(header(&jar, "http://badexample.com/"), None);
}

#[test]
fn unicode_domain_is_compared_as_punycode() {
    let jar = Jar::new();
    let cookie = jar
        .set_at(
            &url("http://a.xn--mnchen-3ya.de/"),
            "a=1; Domain=München.de",
            NOW,
        )
        .unwrap();
    assert_eq!(cookie.domain, "xn--mnchen-3ya.de");
}

#[test]
fn ip_hosts_never_match_as_subdomains() {
    let jar = Jar::new();
    assert!(
        jar.set_at(&url("http://10.1.2.3/"), "a=1; Domain=2.3", NOW)
            .is_err()
    );
    jar.set_at(&url("http://[::1]/"), "a=1; Domain=[::1]", NOW)
        .unwrap();
    assert_eq!(header(&jar, "http://[::1]/").unwrap(), "a=1");
    // An imported file may carry a domain that looks like the tail of an IP address.
    let odd = r#"{"cookies":[{"key":"a","value":"1","domain":"2.3","path":"/","hostOnly":false}]}"#;
    assert_eq!(
        header(&Jar::from_json(odd).unwrap(), "http://10.1.2.3/"),
        None
    );
}

#[test]
fn name_prefixes_follow_rfc6265bis() {
    let https = "https://a.example.com/x/y";
    for (from, text, ok) in [
        (https, "__Secure-a=1", false),
        (https, "__Secure-a=1; Secure", true),
        ("http://a.example.com/", "__Secure-a=1; Secure", false),
        ("http://localhost/", "__Secure-a=1; Secure", true),
        (https, "__secure-a=1", false),
        (https, "__Host-a=1; Secure; Path=/", true),
        (https, "__Host-a=1; Secure", false),
        ("https://a.example.com/", "__Host-a=1; Secure", false),
        (https, "__Host-a=1; Secure; Path=/x", false),
        (https, "__Host-a=1; Path=/", false),
        (
            https,
            "__Host-a=1; Secure; Path=/; Domain=a.example.com",
            false,
        ),
        (https, "__HOST-a=1; Path=/", false),
        (https, "__Host-a", false),
        (https, "=__Secure-a=1", false),
    ] {
        let got = Jar::new().set_at(&url(from), text, NOW);
        assert_eq!(got.is_ok(), ok, "{from} {text}: {got:?}");
    }
}

#[test]
fn line_breaks_never_reach_the_cookie_header() {
    let jar = Jar::new();
    for text in ["a=1\r\nX: y", "a\n=1", "a=1\0"] {
        assert!(matches!(
            jar.set(&url("http://h.com/"), text),
            Err(CookieError::Syntax(_))
        ));
    }
    let file = r#"{"cookies":[{"key":"a","value":"1\r\nX: y","domain":"h.com","path":"/"}]}"#;
    assert!(matches!(Jar::from_json(file), Err(CookieError::File(_))));
}

#[test]
fn errors_and_debug_never_show_the_value() {
    let jar = Jar::new();
    let u = url("http://a.example.com/");
    for text in [
        "a=hunter2; Domain=other.com",
        "a=hunter2\u{1}",
        "hunter2; Domain=com",
        "__Host-a=hunter2",
    ] {
        let error = jar.set(&u, text).unwrap_err();
        assert!(!format!("{error} {error:?}").contains("hunter2"), "{error}");
    }
    jar.set(&u, "a=hunter2").unwrap();
    assert!(!format!("{jar:?}").contains("hunter2"));
    for file in [
        r#"{"cookies":[{"key":"a","value":"1","domain":"h.com","secure":"hunter2"}]}"#,
        r#"{"cookies":[{"key":"a","value":"1","domain":"h.com","expires":"hunter2"}]}"#,
        r#"{"cookies":"hunter2"}"#,
    ] {
        let error = Jar::from_json(file).unwrap_err();
        assert!(!format!("{error} {error:?}").contains("hunter2"), "{error}");
    }
}

#[test]
fn remove_and_clear_only_touch_what_the_url_receives() {
    let fill = || {
        let jar = Jar::new();
        let u = url("https://a.example.com/");
        for text in [
            "root=1",
            "root=2; Path=/deep",
            "dom=1; Domain=example.com",
            "sec=1; Secure",
        ] {
            jar.set(&u, text).unwrap();
        }
        jar
    };
    let jar = fill();
    let plain = url("http://a.example.com/");
    assert!(jar.remove(&plain, "root"));
    assert!(!jar.remove(&plain, "root"));
    assert!(!jar.remove(&plain, "sec"));
    assert_eq!(
        header(&jar, "https://a.example.com/deep").unwrap(),
        "root=2; dom=1; sec=1"
    );

    let jar = fill();
    jar.clear(Some(&plain));
    assert_eq!(names(&jar.all()), ["root", "sec"]);
    jar.clear(None);
    assert!(jar.all().is_empty());
}

#[test]
fn store_keeps_good_cookies_next_to_bad_ones() {
    let jar = Jar::new();
    let u = url("http://h.com/");
    assert_eq!(CookieStore::header_for(&jar, &u), None);
    let refused = jar.store(
        &u,
        &[
            "a=1".into(),
            " b = 2; Domain=com".into(),
            String::new(),
            "__Host-x".into(),
            "c=3".into(),
        ],
    );
    assert_eq!(CookieStore::header_for(&jar, &u).unwrap(), "a=1; c=3");
    let expected = [
        ("b", "\"com\" is a domain shared by many owners"),
        ("", "there is no name and value"),
        (
            "",
            "a cookie with no name has a value starting with __Secure- or __Host-",
        ),
    ];
    let refused: Vec<_> = refused.iter().map(|c| (&*c.name, &*c.reason)).collect();
    assert_eq!(refused, expected);
}

#[test]
fn many_threads_share_one_jar() {
    let jar = Jar::new();
    std::thread::scope(|scope| {
        for thread in 0..8 {
            let jar = &jar;
            scope.spawn(move || {
                let u = url(&format!("http://h{thread}.example.com/"));
                for n in 0..100 {
                    jar.set(&u, &format!("c{n}={thread}")).unwrap();
                    jar.set(&u, &format!("shared{n}={thread}; Domain=example.com"))
                        .unwrap();
                    assert!(jar.matching(&u).len() > n);
                }
            });
        }
    });
    assert_eq!(jar.all().len(), 8 * 100 + 100);
}

/// Browsers send this cookie back too, although the server wrote an unencoded `Path`.
#[test]
fn path_written_without_encoding_still_matches() {
    let jar = Jar::new();
    let from = url("http://h.com/h%E1%BB%93%20s%C6%A1/1");
    jar.set_at(&from, "a=1; Path=/hồ sơ", NOW).unwrap();
    assert_eq!(
        header(&jar, "http://h.com/h%E1%BB%93%20s%C6%A1/2").unwrap(),
        "a=1"
    );
    assert_eq!(header(&jar, "http://h.com/h%E1%BB%93/2"), None);
}

#[test]
fn cookies_do_not_depend_on_the_port() {
    let jar = Jar::new();
    let mut from = url("http://localhost/");
    from.port = Some(3000);
    jar.set_at(&from, "a=1", NOW).unwrap();
    let mut to = url("http://localhost/");
    to.port = Some(8080);
    assert_eq!(jar.header_for_at(&to, NOW).unwrap(), "a=1");
}

#[test]
fn a_broken_max_age_does_not_cancel_the_good_one() {
    let jar = Jar::new();
    let set = |text: &str| {
        jar.set_at(&url("http://h.com/"), text, NOW)
            .unwrap()
            .expires
    };
    assert_eq!(set("a=1; Max-Age=60; Max-Age=abc"), Some(NOW + 60));
    assert_eq!(set("a=1; Max-Age=60; Max-Age=90"), Some(NOW + 90));
    assert_eq!(set("a=1; Max-Age=abc"), None);
}

#[test]
fn an_ip_address_has_no_subdomains_to_share_with() {
    let jar = Jar::new();
    let cookie = jar.set_at(&url("http://127.0.0.1/"), "a=1; Domain=127.0.0.1", NOW);
    assert!(cookie.unwrap().host_only);
}
