use s1post_inspect::msgpack::to_json;

fn read(bytes: &[u8]) -> String {
    to_json(bytes).unwrap()
}

#[test]
fn maps_lists_and_text() {
    // {"tên": "Dế", "ids": [1, -1, 300], "ok": true, "no": null}
    let bytes =
        b"\x84\xa4t\xc3\xaan\xa4D\xe1\xba\xbf\xa3ids\x93\x01\xff\xcd\x01\x2c\xa2ok\xc3\xa2no\xc0";
    assert_eq!(
        read(bytes),
        r#"{"tên":"Dế","ids":[1,-1,300],"ok":true,"no":null}"#
    );
}

#[test]
fn every_size_of_number_is_exact() {
    assert_eq!(
        read(b"\xcf\xff\xff\xff\xff\xff\xff\xff\xff"),
        "18446744073709551615"
    );
    assert_eq!(read(b"\xd3\x80\0\0\0\0\0\0\0"), "-9223372036854775808");
    assert_eq!(read(b"\xd0\x80"), "-128");
    assert_eq!(read(b"\xd1\xff\x00"), "-256");
    assert_eq!(read(b"\xca\x3f\xc0\0\0"), "1.5");
    assert_eq!(read(b"\xcb\x3f\xb9\x99\x99\x99\x99\x99\x9a"), "0.1");
    assert_eq!(read(b"\xcb\x7f\xf0\0\0\0\0\0\0"), "\"inf\"");
}

#[test]
fn bytes_types_and_odd_keys_still_fit_in_json() {
    assert_eq!(read(b"\xc4\x02\x00\xff"), r#"{"$bytes":"00ff"}"#);
    assert_eq!(read(b"\xd4\xff\x07"), r#"{"$type":-1,"$bytes":"07"}"#);
    assert_eq!(read(b"\x81\x01\x02"), r#"{"1":2}"#);
    assert_eq!(read(b"\x01\x02"), "1\n2");
    assert_eq!(read(b"\xa3\"\n\\"), r#""\"\n\\""#);
}

#[test]
fn objects_used_as_keys_cannot_blow_up_the_text() {
    // Each level is an object whose key is the level inside, so the escaping doubles at every level.
    let nested = |depth| [vec![0x81; depth], vec![0xa1, b'"'], vec![0xc0; depth]].concat();
    assert_eq!(read(&nested(1)), r#"{"\"":null}"#);
    assert_eq!(read(&nested(2)), r#"{"{\"\\\"\":null}":null}"#);
    assert!(to_json(&nested(26)).is_err());
}

#[test]
fn broken_data_is_refused() {
    for bytes in [
        &b"\xa5abc"[..],
        b"\x92\x01",
        b"\xc1",
        b"\xdd\xff\xff\xff\xff",
        b"\xdb\xff\xff\xff\xff",
        &[0x91; 5000],
    ] {
        assert!(to_json(bytes).is_err());
    }
}
