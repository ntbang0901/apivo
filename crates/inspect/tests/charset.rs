use s1post_inspect::charset::{Reader, Source, decode, detect, encode};

const VIETNAMESE: &[u8] = b"Ti\xea\xecng Vi\xea\xf2t, \xf0\xfd\xf5ng";

fn read(body: &[u8], charset: &str) -> String {
    decode(body, charset).unwrap().text
}

#[test]
fn the_header_names_the_charset() {
    for (header, name) in [
        ("text/html; charset=windows-1258", "windows-1258"),
        ("text/html;CHARSET=\"Shift_JIS\"", "Shift_JIS"),
        ("text/plain; charset=latin1", "windows-1252"),
        ("text/plain; charset = 'utf-8' ; x=1", "UTF-8"),
    ] {
        assert_eq!(detect(header, b"abc"), (name, Source::Header));
    }
}

#[test]
fn an_unknown_charset_is_ignored() {
    assert_eq!(
        detect("text/plain; charset=tieng-viet", b"abc"),
        ("UTF-8", Source::Default)
    );
    assert_eq!(decode(b"abc", "tieng-viet"), None);
}

#[test]
fn a_mark_at_the_start_wins_and_is_not_shown() {
    let body = b"\xef\xbb\xbfabc";
    assert_eq!(
        detect("text/plain; charset=gbk", body),
        ("UTF-8", Source::Mark)
    );
    assert_eq!(read(body, "utf-8"), "abc");
    let wide = b"\xff\xfea\0b\0";
    assert_eq!(detect("", wide), ("UTF-16LE", Source::Mark));
    assert_eq!(read(wide, "UTF-16LE"), "ab");
}

#[test]
fn pages_and_xml_can_name_their_own_charset() {
    let page = b"<html><head><meta http-equiv=Content-Type content='text/html; charset=euc-kr'>";
    assert_eq!(detect("text/html", page), ("EUC-KR", Source::Content));
    let page = b"<META CHARSET=\"Big5\">";
    assert_eq!(detect("text/html", page), ("Big5", Source::Content));
    let xml = b"<?xml version=\"1.0\" encoding='koi8-r'?><a charset='gbk'/>";
    assert_eq!(detect("text/xml", xml), ("KOI8-R", Source::Content));
}

#[test]
fn wide_text_without_a_mark_is_noticed() {
    assert_eq!(detect("", b"{\0}\0").0, "UTF-16LE");
    assert_eq!(detect("", b"\0{\0}").0, "UTF-16BE");
    assert_eq!(detect("", b"\0\0\0\0").0, "UTF-8");
    assert_eq!(detect("", b"").0, "UTF-8");
}

#[test]
fn vietnamese_in_windows_1258_uses_whole_letters() {
    assert_eq!(read(VIETNAMESE, "windows-1258"), "Tiếng Việt, đương");
}

#[test]
fn bytes_that_do_not_fit_are_reported() {
    let decoded = decode(VIETNAMESE, "utf-8").unwrap();
    assert!(decoded.broken);
    assert!(decoded.text.contains('\u{fffd}'));
    assert!(!decode("đủ dấu".as_bytes(), "utf-8").unwrap().broken);
}

#[test]
fn a_page_inside_json_does_not_speak_for_it() {
    let body = br#"{"html": "<meta charset=windows-1258>"}"#;
    assert_eq!(detect("application/json", body), ("UTF-8", Source::Default));
}

#[test]
fn text_written_back_is_read_the_same_whatever_was_declared() {
    for (header, text) in [
        ("text/plain; charset=iso-8859-1", "café"),
        ("text/plain; charset=windows-1258", "Tiếng Việt 🐸"),
        ("application/json; charset=utf-16", "Đơn hàng"),
        ("text/html", "<meta charset=windows-1252><p>Số đỏ</p>"),
        ("application/json", "\"é\""),
        ("", ""),
    ] {
        let body = encode(text, header);
        let (charset, _) = detect(header, &body);
        assert_eq!(read(&body, charset), text, "{header}");
    }
    assert_eq!(encode("é", "text/plain; charset=latin1"), b"\xe9");
    assert_eq!(encode("é", "text/plain"), "é".as_bytes());
}

#[test]
fn reading_piece_by_piece_gives_what_reading_at_once_gives() {
    for (body, charset) in [
        (VIETNAMESE, "windows-1258"),
        ("\u{feff}Số đỏ 😀".as_bytes(), "utf-8"),
        (b"\xff\xfea\0b\0", "UTF-16LE"),
        (b"h\xe1\xba", "utf-8"),
    ] {
        for cut in 0..=body.len() {
            let mut reader = Reader::new(charset);
            let mut text = reader.push(&body[..cut]);
            text.push_str(&reader.push(&body[cut..]));
            text.push_str(&reader.finish());
            assert_eq!(text, read(body, charset), "{charset}, split at byte {cut}");
        }
    }
}
