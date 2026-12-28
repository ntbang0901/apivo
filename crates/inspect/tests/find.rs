use s1post_inspect::find::{Finder, Query};

fn query(text: &str) -> Query {
    Query {
        text: text.into(),
        ..Query::default()
    }
}

fn pattern(text: &str) -> Query {
    Query {
        regex: true,
        ..query(text)
    }
}

/// The pieces of the original text that matched.
fn found<'a>(query: &Query, text: &'a str) -> Vec<&'a str> {
    let hits = Finder::new(query).unwrap().find(text).unwrap();
    hits.into_iter().map(|hit| &text[hit.range]).collect()
}

fn replaced(query: &Query, text: &str, with: &str) -> String {
    let finder = Finder::new(query).unwrap();
    let mut out = String::new();
    let mut from = 0;
    for hit in finder.find(text).unwrap() {
        out += &text[from..hit.range.start];
        out += &finder.replacement(text, &hit, with);
        from = hit.range.end;
    }
    out + &text[from..]
}

fn problem(text: &str) -> (String, usize) {
    let error = Finder::new(&pattern(text))
        .err()
        .expect("the pattern must be invalid");
    (error.message, error.at)
}

#[test]
fn plain_text_ignores_case_and_vietnamese_marks() {
    assert_eq!(
        found(&query("ds sach"), "DS SÁCH, ds sạch"),
        ["DS SÁCH", "ds sạch"]
    );
    assert_eq!(found(&query("dang ky"), "Đăng Ký tài khoản"), ["Đăng Ký"]);
    assert_eq!(
        found(&query("truong"), "trường TRƯỚNG"),
        ["trường", "TRƯỚNG"]
    );
    let exact = Query {
        marks: true,
        ..query("sách")
    };
    assert_eq!(found(&exact, "SÁCH sạch sach"), ["SÁCH"]);
    let exact = Query {
        case: true,
        marks: true,
        ..query("Sách")
    };
    assert_eq!(found(&exact, "Sách sách SÁCH"), ["Sách"]);
    let cased = Query {
        case: true,
        ..query("Sach")
    };
    assert_eq!(found(&cased, "Sách sách Sach"), ["Sách", "Sach"]);
}

#[test]
fn matches_keep_their_place_when_letters_change_size() {
    // Combining marks after a letter, emoji and capitals that grow when lowercased.
    assert_eq!(found(&query("sach"), "👩‍🚀 sa\u{301}ch"), ["sa\u{301}ch"]);
    assert_eq!(found(&query("e"), "me\u{302}\u{301}!"), ["e\u{302}\u{301}"]);
    assert_eq!(found(&query("x"), "İİx"), ["x"]);
    assert_eq!(found(&query("🙂"), "a🙂b🙂"), ["🙂", "🙂"]);
}

#[test]
fn nothing_matches_an_empty_query() {
    assert!(found(&query(""), "abc").is_empty());
    assert!(found(&pattern(""), "abc").is_empty());
    assert!(found(&query("a"), "").is_empty());
    assert!(found(&pattern("x*"), "abc").is_empty());
    // Only combining marks folds to nothing.
    assert!(found(&query("\u{301}"), "abc").is_empty());
}

#[test]
fn whole_words_only() {
    let word = Query {
        word: true,
        ..query("id")
    };
    assert_eq!(
        found(&word, "id idx grid user_id {id} ID"),
        ["id", "id", "ID"]
    );
    let path = Query {
        word: true,
        ..query("/v1/")
    };
    assert_eq!(found(&path, "a/v1/b").len(), 1);
    let both = Query {
        word: true,
        ..pattern("b.k")
    };
    assert_eq!(found(&both, "book bok"), ["bok"]);
}

#[test]
fn patterns_follow_javascript() {
    let cases: &[(&str, &str, &[&str])] = &[
        ("b[ao]n+", "ban bonn bin", &["ban", "bonn"]),
        (r"\d{2,3}", "1 12 1234", &["12", "123"]),
        (r"\d{2}", "12345", &["12", "34"]),
        ("a|ab", "ab", &["a"]),
        ("(?:ab)+?", "abab", &["ab", "ab"]),
        (r"^\w+$", "một\nhai ba\r\nbốn", &["một", "bốn"]),
        (r"\bv\d\b", "v1 xv1 v12", &["v1"]),
        (r"\Bb", "ab b", &["b"]),
        ("[^a-c]+", "abxyc", &["xy"]),
        (r"[\d.-]+", "1.2-3 x", &["1.2-3"]),
        ("[A-Z]+", "abC", &["abC"]),
        ("foo(?=bar)", "foobar foobaz", &["foo"]),
        ("foo(?!bar)", "foobar foobaz", &["foo"]),
        (r"(\w)\1", "book", &["oo"]),
        (r"{{\w+}}", "{{token}}/x", &["{{token}}"]),
        (r"a{,2}", "a{,2}", &["a{,2}"]),
        (r"\x41\u0042\/", "ab/", &["ab/"]),
        ("(a*)*b", "aab", &["aab"]),
        ("(a?)+", "aa", &["aa"]),
        (".", "a\n👍", &["a", "👍"]),
        ("[Đđ]ăng", "ĐĂNG đang", &["ĐĂNG", "đang"]),
        ("x{0}y", "y", &["y"]),
    ];
    for (text, input, wanted) in cases {
        assert_eq!(found(&pattern(text), input), *wanted, "{text}");
    }
    let cased = Query {
        case: true,
        ..pattern("[A-Z]+")
    };
    assert_eq!(found(&cased, "abC"), ["C"]);
}

#[test]
fn replacement_understands_groups() {
    assert_eq!(replaced(&query("/v1/"), "/v1/a/V1/", "/$1/"), "/$1/a/$1/");
    let swap = pattern(r"(\w+)=(\w+)");
    assert_eq!(replaced(&swap, "A=b c=Đ", "$2:$1"), "b:A Đ:c");
    assert_eq!(replaced(&swap, "a=b", "$&$$$3$"), "a=b$$3$");
    assert_eq!(replaced(&swap, "a=b", "$10"), "a0");
    assert_eq!(
        replaced(&pattern("(?<so>\\d)(x)?"), "1", "[$<so>$2$<la>]"),
        "[1$<la>]"
    );
}

#[test]
fn wrong_patterns_say_what_and_where() {
    assert_eq!(problem("a(b"), ("this ( is never closed".into(), 1));
    assert_eq!(problem("ab)"), ("unmatched )".into(), 2));
    assert_eq!(problem("[a"), ("this [ is never closed".into(), 0));
    assert_eq!(
        problem("*a"),
        ("there is nothing to repeat before *".into(), 0)
    );
    assert_eq!(problem("a**"), ("unexpected quantifier".into(), 2));
    assert_eq!(problem("a\\").1, 1);
    assert_eq!(
        problem("[z-a]"),
        ("this character range is reversed".into(), 1)
    );
    assert_eq!(problem("a{3,1}").1, 1);
    assert_eq!(problem("a{5000}").1, 1);
    assert_eq!(problem("(?<=a)b").1, 0);
    assert_eq!(problem(r"\2(a)").1, 0);
    assert_eq!(problem(r"\p{L}").1, 0);
    assert_eq!(problem(&"(".repeat(5000)).1, 100);
    assert_eq!(
        problem("((a{900}){900}){900}").0,
        "this expression is too long"
    );
}

#[test]
fn letters_with_loose_marks_are_the_same_letters() {
    let exact = Query {
        marks: true,
        ..query("sách Việt mượn Ặ")
    };
    let loose = "Sa\u{301}ch Vie\u{323}\u{302}t mu\u{31b}o\u{31b}\u{323}n A\u{323}\u{306}!";
    assert_eq!(found(&exact, loose), [loose.trim_end_matches('!')]);
    let typed = Query {
        marks: true,
        ..query("sa\u{301}ch")
    };
    assert_eq!(found(&typed, "sách sach"), ["sách"]);
    // A letter with a mark is not the plain letter followed by a mark.
    let bare = Query {
        marks: true,
        case: true,
        ..query("sa")
    };
    assert!(found(&bare, "sa\u{301}ch").is_empty());
    let both = Query {
        marks: true,
        ..pattern("s[áà]ch")
    };
    assert_eq!(found(&both, "sa\u{301}ch"), ["sa\u{301}ch"]);
}

#[test]
fn patterns_that_backtrack_a_lot_still_finish() {
    let input = format!("{}!", "a".repeat(5000));
    assert!(found(&pattern("(a+)+$"), &input).is_empty());
    assert_eq!(found(&pattern("(a+)+!"), &input), [input.as_str()]);
    let started = std::time::Instant::now();
    assert!(found(&pattern("a.*b.*c.*d"), &"abc ".repeat(5000)).is_empty());
    assert!(started.elapsed().as_secs() < 5);
    // Memoizing must not lose results: lookahead, groups and several adjacent matches.
    let twice = "a".repeat(3000) + "!b" + &"a".repeat(3000) + "!b";
    let hits = Finder::new(&pattern("((?:a|a)+)(?=!)(!)b")).unwrap();
    let hits = hits.find(&twice).unwrap();
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[1].groups[0], Some(3002..6002));
}

#[test]
fn heavy_patterns_stop_instead_of_hanging() {
    let finder = Finder::new(&pattern(r"(a+)+\1$")).unwrap();
    assert!(finder.find(&format!("{}!", "a".repeat(64))).is_err());
    // Very long text with an ordinary pattern still finishes.
    let long = "abc def ".repeat(200_000);
    let finder = Finder::new(&pattern(r"d\w+")).unwrap();
    assert_eq!(finder.find(&long).unwrap().len(), 200_000);
}
