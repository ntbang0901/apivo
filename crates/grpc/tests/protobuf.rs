use std::collections::HashMap;

use s1post_grpc::{
    MethodKind, Schema, Sources, ValueShape, frame,
    json::{self, Options},
    status,
};

struct Files(HashMap<String, Vec<u8>>);

impl Sources for Files {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.0.get(path).cloned()
    }
}

const SHOP: &str = include_str!("../../testkit/grpc/api/shop.proto");
const MONEY: &str = include_str!("../../testkit/grpc/api/shared/money.proto");
const PAGE: &str = include_str!("../../testkit/grpc/vendor/common/page.proto");

fn files(entries: &[(&str, &str)]) -> Files {
    let entries = entries.iter();
    Files(
        entries
            .map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec()))
            .collect(),
    )
}

fn workspace() -> Files {
    files(&[
        ("proto/shop.proto", SHOP),
        ("proto/shared/money.proto", MONEY),
        ("vendor/common/page.proto", PAGE),
    ])
}

fn shop() -> Schema {
    Schema::compile(
        &workspace(),
        &["proto/shop.proto".into()],
        &["vendor".into()],
    )
    .unwrap()
}

fn round(text: &str, show_defaults: bool) -> String {
    let order = shop().message("shop.v1.Order").unwrap();
    let data = json::read(&order, text).unwrap();
    json::write(&order, &data, Options { show_defaults })
        .unwrap()
        .text
}

fn value(text: &str) -> serde_json::Value {
    serde_json::from_str(text).unwrap()
}

#[test]
fn a_missing_import_names_the_file_and_the_line() {
    let problems = Schema::compile(&workspace(), &["proto/shop.proto".into()], &[]).unwrap_err();
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert_eq!(problems[0].missing.as_deref(), Some("common/page.proto"));
    assert_eq!(problems[0].file, "proto/shop.proto");
    assert_eq!(problems[0].line, Some(5));
}

#[test]
fn imports_are_found_in_parent_folders_and_two_chosen_files_do_not_clash() {
    let sources = files(&[
        (
            "proto/shop/v1/order.proto",
            "\u{feff}syntax = \"proto3\"; package s; import \"shop/v1/money.proto\"; message A { M m = 1; }",
        ),
        (
            "proto/shop/v1/money.proto",
            "syntax = \"proto3\"; package s; message M {}",
        ),
        (
            "proto/api.proto",
            "syntax = \"proto3\"; package s; import \"google/type/money.proto\"; import \"google/api/annotations.proto\"; service S { rpc Pay(google.type.Money) returns (google.type.Money) { option (google.api.http) = { get: \"/pay\" }; } }",
        ),
    ]);
    let chosen = [
        "proto/shop/v1/order.proto".into(),
        "proto/shop/v1/money.proto".into(),
        "proto/api.proto".into(),
    ];
    let schema = Schema::compile(&sources, &chosen, &[]).unwrap();
    assert!(schema.message("s.A").is_some());
    assert!(schema.method("s.S.Pay").is_some());
}

#[test]
fn a_syntax_error_points_at_its_place() {
    let sources = files(&[(
        "a.proto",
        "syntax = \"proto3\";\nmessage A {\n  strin g = 1\n}\n",
    )]);
    let problems = Schema::compile(&sources, &["a.proto".into()], &[]).unwrap_err();
    assert_eq!(
        (problems[0].line, problems[0].file.as_str()),
        (Some(4), "a.proto"),
        "{problems:?}"
    );
}

#[test]
fn services_carry_comments_kinds_and_deprecation() {
    let services = shop().services();
    assert_eq!(services.len(), 1);
    assert_eq!(services[0].comment, "Orders.");
    let method = |name: &str| {
        let path = format!("shop.v1.Orders/{name}");
        services[0]
            .methods
            .iter()
            .find(|one| one.path == path)
            .unwrap()
    };
    assert_eq!(method("Echo").kind, MethodKind::Unary);
    assert_eq!(method("Echo").comment, "Returns exactly what was sent.");
    assert_eq!(method("Collect").kind, MethodKind::ClientStream);
    assert_eq!(method("Spread").kind, MethodKind::ServerStream);
    assert_eq!(method("Chat").kind, MethodKind::Bidi);
    assert!(method("Old").deprecated);
}

#[test]
fn shape_lists_reachable_types() {
    let shape = shop().shape("shop.v1.Order").unwrap();
    let order = shape
        .messages
        .iter()
        .find(|one| one.name == "shop.v1.Order")
        .unwrap();
    assert_eq!(order.fields[0].name, "id");
    assert_eq!(order.fields[0].comment, "Order id, never changes.");
    let notes = order
        .fields
        .iter()
        .find(|field| field.name == "notes")
        .unwrap();
    assert_eq!(notes.map_key.as_deref(), Some("int32"));
    assert_eq!(notes.value, ValueShape::Scalar("string".into()));
    let card = order
        .fields
        .iter()
        .find(|field| field.name == "card")
        .unwrap();
    assert_eq!(card.oneof.as_deref(), Some("pay"));
    let maybe = order
        .fields
        .iter()
        .find(|field| field.name == "maybe")
        .unwrap();
    assert_eq!(maybe.oneof, None);
    assert!(shape.messages.iter().any(|one| one.name == "shared.Money"));
    let state = &shape
        .enums
        .iter()
        .find(|one| one.name == "shop.v1.State")
        .unwrap();
    assert_eq!(state.values[1].comment, "Paid for.");
}

#[test]
fn a_sample_has_every_field_once_and_reads_back() {
    let schema = shop();
    let text = schema.sample("shop.v1.Order").unwrap();
    let sample = value(&text);
    assert_eq!(sample["state"], "PAID");
    assert_eq!(sample["id"], "0");
    assert!(
        sample.get("card").is_some() && sample.get("cash").is_none(),
        "{text}"
    );
    assert!(sample.get("parent").is_none(), "{text}");
    assert_eq!(sample["lines"][0]["sku"], "");
    assert_eq!(sample["notes"]["0"], "");
    json::read(&schema.message("shop.v1.Order").unwrap(), &text).unwrap();
}

#[test]
fn a_type_that_branches_at_every_level_still_gets_a_short_sample() {
    let depth = 40;
    let nested: String = (0..depth)
        .map(|at| {
            format!(
                "message N{at} {{ N{0} a = 1; N{0} b = 2; int32 c = 3; }}\n",
                at + 1
            )
        })
        .collect();
    let text = format!("syntax = \"proto3\";\n{nested}message N{depth} {{ string x = 1; }}");
    let schema = Schema::compile(&files(&[("a.proto", &text)]), &["a.proto".into()], &[]).unwrap();
    let sample = schema.sample("N0").unwrap();
    assert!(sample.len() < 200_000, "{} byte", sample.len());
    // Drops levels rather than fields: every field of the first message is present.
    for name in ["a", "b", "c"] {
        assert!(value(&sample).get(name).is_some(), "{name} is missing");
    }
    json::read(&schema.message("N0").unwrap(), &sample).unwrap();
}

#[test]
fn a_mistake_in_a_proto_file_says_what_was_expected() {
    let told = |text: &str| {
        let sources = files(&[("a.proto", text)]);
        let problems = Schema::compile(&sources, &["a.proto".into()], &[]).unwrap_err();
        (problems[0].line, problems[0].text.clone())
    };
    assert_eq!(
        told("syntax = \"proto3\";\nmessage A { string x = 1 }"),
        (Some(2), "expected ';' or '[', but found '}'".to_owned())
    );
    assert_eq!(
        told("syntax = \"proto3\";\nmessage A { string x = 1;"),
        (
            None,
            "expected a message field, oneof, reserved range, enum, message, option or '}', but reached end of file"
                .to_owned()
        )
    );
    assert_eq!(
        told("syntax = \"proto3\";\nmessage A {\n  Lạ x = 1;\n}"),
        (Some(3), "this character cannot be used here".to_owned())
    );
    assert_eq!(
        told("syntax = \"proto3\";\nmessage A {\n  La x = 1;\n}"),
        (Some(3), "name 'La' is not defined".to_owned())
    );
    assert_eq!(
        told("syntax = \"proto3\";\nmessage A {}\nmessage A {}"),
        (Some(3), "name 'A' is defined twice".to_owned())
    );
    assert_eq!(
        told("syntax = \"proto3\";\nmessage A {\n  int32 x = 1;\n  int32 y = 1;\n}"),
        (Some(4), "field number '1' is already used".to_owned())
    );
    assert_eq!(
        told("syntax = \"proto3\";\nservice S { rpc X(stream) returns (B); }"),
        (Some(2), "expected a type name, but found ')'".to_owned())
    );
    assert_eq!(
        told("edition = \"2023\";\nmessage A {}"),
        (
            Some(1),
            "this file uses editions, which are not supported yet. Use proto3, or ask the server through reflection".to_owned()
        )
    );
}

#[test]
fn reading_accepts_every_form_protobuf_allows() {
    let text = r#"// chú thích
    {
      "id": "9223372036854775807", "customerName": "Nguyễn 🎉", "state": 2,
      "big": 18446744073709551615, "stamp": [104, 105, 0, 255], "weight": "NaN",
      "ratio": "-Infinity", "lines": [{"sku": "a", "count": 1e3}], "notes": {"10": "b", "-2": "a"},
      "at": "2026-12-26T10:00:00.5Z", "took": "1.5s", "mask": "a,b.c", "boxed": "5",
      "free": {"z": [1, null, "x"], "a": true}, "maybe": 0, /* còn nữa */
      "extra": {"@type": "type.googleapis.com/shared.Money", "currency": "VND"},
      "total": null, "card": null, "cash": 0
    }"#;
    let shown = value(&round(text, false));
    assert_eq!(shown["id"], "9223372036854775807");
    assert_eq!(shown["customer_name"], "Nguyễn 🎉");
    assert_eq!(shown["state"], "SENT");
    assert_eq!(shown["big"], "18446744073709551615");
    assert_eq!(shown["stamp"], "aGkA/w==");
    assert_eq!(shown["weight"], "NaN");
    assert_eq!(shown["ratio"], "-Infinity");
    assert_eq!(shown["lines"][0]["count"], 1000);
    assert_eq!(shown["at"], "2026-12-26T10:00:00.500Z");
    assert_eq!(shown["took"], "1.500s");
    assert_eq!(shown["mask"], "a,b.c");
    assert_eq!(shown["boxed"], "5");
    assert_eq!(shown["free"]["z"], value("[1.0, null, \"x\"]"));
    assert_eq!(shown["maybe"], 0);
    assert_eq!(shown["cash"], 0);
    assert_eq!(shown["extra"]["currency"], "VND");
    assert!(shown.get("card").is_none() && shown.get("total").is_none());
    assert_eq!(round(&round(text, false), false), round(text, false));
}

#[test]
fn printing_keeps_the_declared_order_and_sorts_map_keys() {
    let text = round(
        r#"{"state": "PAID", "notes": {"10": "b", "2": "a"}, "id": 1}"#,
        false,
    );
    assert_eq!(
        text,
        "{\n  \"id\": \"1\",\n  \"state\": \"PAID\",\n  \"notes\": {\n    \"2\": \"a\",\n    \"10\": \"b\"\n  }\n}"
    );
}

#[test]
fn default_fields_show_only_when_asked() {
    assert_eq!(round("{}", false), "{}");
    let shown = value(&round("{}", true));
    assert_eq!(shown["id"], "0");
    assert_eq!(shown["state"], "STATE_UNSPECIFIED");
    assert_eq!(shown["lines"], value("[]"));
    assert_eq!(shown["notes"], value("{}"));
    assert!(shown.get("maybe").is_none() && shown.get("card").is_none());
    assert!(shown.get("total").is_none());
}

#[test]
fn mistakes_are_reported_where_they_are() {
    let order = shop().message("shop.v1.Order").unwrap();
    let fail = |text: &str| json::read(&order, text).unwrap_err();
    let error = fail("{\n  \"lines\": [\n    {\"sku\": \"a\", \"cout\": 2}\n  ]\n}");
    assert_eq!((error.line, error.column), (3, 18));
    assert!(error.text.contains("cout"), "{error}");
    for (text, part) in [
        (r#"{"id": 1.5}"#, "int64"),
        (r#"{"lines": [{"count": 3000000000}]}"#, "out of range"),
        (r#"{"state": "KHONG"}"#, "STATE_UNSPECIFIED"),
        (r#"{"id": 1, "id": 2}"#, "twice"),
        (r#"{"customer_name": "a", "customerName": "b"}"#, "twice"),
        (r#"{"card": "x", "cash": 1}"#, "both belong to"),
        (r#"{"notes": {"x": "a"}}"#, "int32"),
        (r#"{"lines": {}}"#, "array"),
        (r#"{"at": "hôm qua"}"#, "a time like"),
        (r#"{"extra": {"@type": "x/khong.Co", "a": 1}}"#, "khong.Co"),
        (r#"{"id": 1,}"#, "double quotes"),
        ("{} {}", "unexpected content"),
    ] {
        let error = fail(text);
        assert!(error.text.contains(part), "{text}: {error}");
    }
}

#[test]
fn unknown_fields_and_unknown_any_types_do_not_break_a_message() {
    let order = shop().message("shop.v1.Order").unwrap();
    let mut data = json::read(&order, r#"{"id": 5}"#).unwrap();
    data.extend([0xb8, 0x01, 0x01]);
    let written = json::write(&order, &data, Options::default()).unwrap();
    assert_eq!(value(&written.text), value(r#"{"id": "5"}"#));
    assert_eq!(written.unknown.into_iter().collect::<Vec<_>>(), [23]);

    let text = r#"{"extra": {"@type": "x/khong.Co", "value": "aGk="}}"#;
    assert_eq!(value(&round(text, false)), value(text));
    // A string that is not UTF-8 cannot be decoded, and that has to be said.
    assert!(json::write(&order, &[0x12, 0x01, 0xff], Options::default()).is_err());
}

#[test]
fn definitions_from_a_server_load_and_editions_are_refused_without_crashing() {
    use prost::Message;
    let good = Schema::from_set(&shop().to_set()).unwrap();
    assert!(good.method("shop.v1.Orders/Echo").is_some());
    assert!(good.unusable().is_empty());

    let mut set = prost_types::FileDescriptorSet::decode(shop().to_set().as_slice()).unwrap();
    let editions = prost_types::FileDescriptorProto {
        name: Some("moi.proto".into()),
        package: Some("moi".into()),
        syntax: Some("editions".into()),
        service: vec![prost_types::ServiceDescriptorProto {
            name: Some("Moi".into()),
            ..Default::default()
        }],
        ..Default::default()
    };
    set.file.push(editions);
    let mixed = Schema::from_set(&set.encode_to_vec()).unwrap();
    assert!(mixed.method("shop.v1.Orders/Echo").is_some());
    let unusable = &mixed.unusable()[0].text;
    assert!(
        unusable.contains("moi.Moi") && unusable.contains("editions"),
        "{unusable}"
    );
    assert!(Schema::from_set(b"khong phai").is_err());
}

#[test]
fn frames_survive_any_cut_and_refuse_oversize_before_reading() {
    let mut stream = frame::encode(b"xin chao").to_vec();
    stream.extend_from_slice(&frame::encode(b""));
    let mut frames = frame::Frames::new(None, None);
    let mut got = vec![];
    for byte in &stream {
        frames.push(std::slice::from_ref(byte));
        while let Some(message) = frames.next_message().unwrap() {
            got.push(message.to_vec());
        }
    }
    assert_eq!(got, [b"xin chao".to_vec(), vec![]]);
    assert!(!frames.is_partial());

    let mut frames = frame::Frames::new(Some(4), None);
    frames.push(&[0, 255, 255, 255, 255]);
    assert!(matches!(
        frames.next_message(),
        Err(frame::FrameError::TooLarge { max: 4, .. })
    ));
}

#[test]
fn gzip_frames_are_unpacked_within_the_limit() {
    use std::io::Write;
    let mut packed = flate2::write::GzEncoder::new(vec![], flate2::Compression::default());
    packed.write_all(&[b'a'; 1000]).unwrap();
    let packed = packed.finish().unwrap();
    let mut data = vec![1];
    data.extend(u32::try_from(packed.len()).unwrap().to_be_bytes());
    data.extend(packed);
    let read = |max, encoding| {
        let mut frames = frame::Frames::new(max, encoding);
        frames.push(&data);
        frames.next_message()
    };
    assert_eq!(read(None, Some("gzip")).unwrap().unwrap().len(), 1000);
    assert!(read(Some(999), Some("gzip")).is_err());
    assert_eq!(read(None, None), Err(frame::FrameError::Encoding));
}

#[test]
fn status_is_read_from_headers_with_details() {
    use base64::{Engine, engine::general_purpose::STANDARD_NO_PAD};
    use prost::Message;
    let reported = status::read([
        ("grpc-status", "3"),
        ("grpc-message", "kh%C3%B4ng h%E1%BB%A3p l%E1%BB%87 100%"),
    ])
    .unwrap();
    assert_eq!(
        (reported.code, reported.message.as_str()),
        (3, "không hợp lệ 100%")
    );
    assert_eq!(status::read([("content-type", "application/grpc")]), None);
    assert_eq!(status::from_http(401), status::UNAUTHENTICATED);
    assert_eq!(status::name(3), "INVALID_ARGUMENT");

    #[derive(Clone, PartialEq, prost::Message)]
    struct Violation {
        #[prost(string, tag = "1")]
        field: String,
        #[prost(string, tag = "2")]
        description: String,
    }
    #[derive(Clone, PartialEq, prost::Message)]
    struct BadRequest {
        #[prost(message, repeated, tag = "1")]
        field_violations: Vec<Violation>,
    }
    #[derive(Clone, PartialEq, prost::Message)]
    struct Status {
        #[prost(int32, tag = "1")]
        code: i32,
        #[prost(message, repeated, tag = "3")]
        details: Vec<prost_types::Any>,
    }
    let bad = BadRequest {
        field_violations: vec![Violation {
            field: "id".into(),
            description: "phải lớn hơn 0".into(),
        }],
    };
    let status = Status {
        code: 3,
        details: vec![prost_types::Any {
            type_url: "type.googleapis.com/google.rpc.BadRequest".into(),
            value: bad.encode_to_vec(),
        }],
    };
    let encoded = STANDARD_NO_PAD.encode(status.encode_to_vec());
    let reported =
        status::read([("grpc-status", "3"), ("grpc-status-details-bin", &encoded)]).unwrap();
    let details = status::details(&reported.details, None);
    assert_eq!(details[0].kind, "google.rpc.BadRequest");
    assert_eq!(
        value(&details[0].json)["field_violations"][0]["field"],
        "id"
    );
}
