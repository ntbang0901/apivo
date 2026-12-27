use serde_json::json;

use super::*;

fn content(value: Value) -> Content {
    value.as_object().cloned().unwrap_or_default()
}

fn op(id: &str, body: Value) -> Op {
    Op {
        id: id.into(),
        kind: "environment".into(),
        base_content: None,
        base_place: None,
        content: Some(content(body)),
        place: Some(Place {
            parent: None,
            order: 1,
        }),
        delete: false,
    }
}

#[test]
fn key_order_does_not_change_the_digest() {
    let a = content(json!({"a": 1, "b": {"c": [1, {"e": "é", "d": null}]}}));
    let b = content(json!({"b": {"c": [1, {"d": null, "e": "é"}]}, "a": 1}));
    let c = content(json!({"a": 1, "b": {"c": [{"e": "é", "d": null}, 1]}}));
    assert_eq!(digest(&a), digest(&b));
    assert_ne!(digest(&a), digest(&c));
}

#[test]
fn large_numbers_keep_their_digits() {
    let a = content(json!({"n": 9_007_199_254_740_993_u64}));
    let b = content(json!({"n": 9_007_199_254_740_992_u64}));
    assert_ne!(digest(&a), digest(&b));
}

#[test]
fn a_well_formed_change_has_no_fault() {
    let op = op(
        "e-1.A_b",
        json!({"kind": "environment", "name": "Thử 🚀", "variables": [
            {"name": "a", "value": "thường"},
            {"name": "b", "secret": true},
            {"name": "c", "secret": true, "value": ""},
            {"name": "d", "secret": true, "value": null},
            {"name": "e", "secret": true, "value": "{{vault:Khóa}}"},
            {"name": "f", "secret": false, "value": "x"},
        ]}),
    );
    assert_eq!(fault(&op), None);
}

#[test]
fn a_secret_variable_carrying_a_value_is_refused() {
    for value in [
        json!("abc"),
        json!(12345),
        json!(["x"]),
        json!("{{token}}"),
        json!("{{vault:a}}s3cr3t"),
        json!("{{vault:a}}s3cr3t{{vault:b}}"),
    ] {
        let op = op(
            "e1",
            json!({"kind": "environment", "variables": [{"name": "k", "secret": true, "value": value}]}),
        );
        assert!(fault(&op).is_some(), "{value}");
    }
}

#[test]
fn ids_and_kinds_are_checked() {
    let body = json!({"kind": "environment"});
    let long = "a".repeat(101);
    for id in ["", "a b", "a/b", "é", long.as_str()] {
        assert!(fault(&op(id, body.clone())).is_some(), "{id:?}");
    }
    assert_eq!(fault(&op(&"a".repeat(100), body.clone())), None);
    assert!(fault(&op("e1", json!({"name": "thiếu loại"}))).is_some());
    assert!(fault(&op("e1", json!({"kind": "folder"}))).is_some());
    let mut bad_parent = op("e1", body);
    bad_parent.place = Some(Place {
        parent: Some("../x".into()),
        order: 0,
    });
    assert!(fault(&bad_parent).is_some());
}

#[test]
fn outcomes_are_written_the_way_clients_read_them() {
    let done = Outcome::Done {
        content_rev: 2,
        place_rev: 3,
    };
    assert_eq!(
        serde_json::to_value(&done).unwrap(),
        json!({"done": {"contentRev": 2, "placeRev": 3}})
    );
    assert_eq!(
        serde_json::to_value(Outcome::ParentGone).unwrap(),
        json!("parentGone")
    );
    let op: Op =
        serde_json::from_value(json!({"id": "a", "kind": "folder", "basePlace": 4})).unwrap();
    assert_eq!(
        (op.base_place, op.delete, op.content),
        (Some(4), false, None)
    );
}
