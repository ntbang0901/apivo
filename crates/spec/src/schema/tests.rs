use serde_json::{Value as Json, json};

use super::*;
use crate::{files::Files, testing::Folder};

/// The sample of schema `root` of a file, after making sure it is valid.
fn sample_as(document: &Json, side: Side, names_types: bool) -> Json {
    let text = document.to_string();
    let folder = Folder::new(&[("a.json", &text)]);
    let files = Files::load(folder.bytes("a.json"), &folder).unwrap();
    let schemas = Schemas::new(Refs::new(&files));
    let root = files.root().get("root").unwrap();
    let value = Sampler::new(&schemas, side, names_types).sample(root);
    if !names_types {
        assert_eq!(schemas.check(&value, root, side), Ok(()), "{value:#}");
    }
    value
}

fn sample(schema: Json) -> Json {
    sample_as(&json!({ "root": schema }), Side::Request, false)
}

fn sample_with(root: Json, schemas: Json) -> Json {
    let document = json!({ "root": root, "s": schemas });
    sample_as(&document, Side::Request, false)
}

#[test]
fn values_follow_the_order_example_default_enum_type() {
    assert_eq!(
        sample(json!({
            "type": "object",
            "properties": {
                "a": { "type": "string", "example": "Đơn 😀", "default": "b", "enum": ["Đơn 😀", "b"] },
                "b": { "type": "string", "default": "b", "enum": ["a", "b"] },
                "c": { "type": "string", "enum": ["a", "b"] },
                "d": { "type": "string" },
                "e": { "type": "integer" },
                "f": { "type": "number" },
                "g": { "type": "boolean", "default": false },
                "h": { "type": "array", "items": { "type": "string", "format": "uuid" }, "default": [] },
                "i": { "const": 9_007_199_254_740_993_i64 },
                "k": { "type": ["null", "string"], "examples": ["x"] },
            },
        })),
        json!({
            "a": "Đơn 😀", "b": "b", "c": "a", "d": "string", "e": 1, "f": 1.5, "g": false,
            "h": ["123e4567-e89b-42d3-a456-426614174000"], "i": 9_007_199_254_740_993_i64, "k": "x",
        })
    );
}

#[test]
fn an_example_of_the_wrong_kind_is_corrected_or_passed_over() {
    assert_eq!(sample(json!({ "type": "integer", "example": "12" })), 12);
    assert_eq!(sample(json!({ "type": "string", "example": 12 })), "12");
    assert_eq!(sample(json!({ "type": "integer", "example": "nhiều" })), 1);
    assert_eq!(
        sample(json!({ "type": "string", "maxLength": 3, "example": "quá dài" })),
        "ing"
    );
}

#[test]
fn limits_are_respected() {
    assert_eq!(
        sample(json!({ "type": "integer", "minimum": 10, "multipleOf": 7 })),
        14
    );
    assert_eq!(
        sample(json!({ "type": "integer", "minimum": 5, "exclusiveMinimum": true })),
        6
    );
    assert_eq!(
        sample(json!({ "type": "integer", "exclusiveMaximum": 0 })),
        -1
    );
    assert_eq!(
        sample(json!({ "type": "integer", "minimum": 9_007_199_254_740_993_i64 })),
        9_007_199_254_740_993_i64
    );
    assert_eq!(
        sample(json!({ "type": "number", "minimum": 0, "maximum": 1 })),
        0.5
    );
    assert_eq!(
        sample(json!({ "type": "number", "minimum": 2.05, "multipleOf": 0.1 })),
        2.1
    );
    for schema in [
        json!({ "type": "string", "minLength": 40 }),
        json!({ "type": "string", "maxLength": 2 }),
        json!({ "type": "string", "pattern": "^[A-Z]{3}-\\d+$", "minLength": 8 }),
        json!({ "type": "string", "format": "email", "maxLength": 5 }),
        json!({ "type": "array", "items": { "enum": ["a", "b", "c"] }, "minItems": 3, "uniqueItems": true }),
        json!({ "type": "array", "items": { "type": "object", "properties": { "id": { "type": "integer" } } }, "minItems": 2, "uniqueItems": true }),
        json!({ "type": "array", "items": { "type": "string" }, "maxItems": 0 }),
        json!({ "type": "object", "minProperties": 2, "additionalProperties": { "type": "integer" } }),
        json!({ "type": "object", "maxProperties": 1, "properties": { "a": {}, "b": {} }, "required": ["b"] }),
        json!({ "type": "object", "patternProperties": { "^x-[a-z]+$": { "type": "boolean" } }, "additionalProperties": false }),
        json!({ "type": "object", "required": ["lạ"] }),
        json!({ "prefixItems": [{ "type": "string" }, { "type": "integer" }], "items": false }),
        json!({ "type": "array", "items": { "type": "integer" }, "contains": { "minimum": 5 } }),
        json!({ "type": "integer", "minimum": -1e40, "exclusiveMaximum": 1e40 }),
        json!({ "type": "integer", "maximum": 1e300, "multipleOf": 3 }),
    ] {
        sample(schema);
    }
}

#[test]
fn fields_of_the_other_direction_are_left_out() {
    let document = json!({
        "root": {
            "type": "object",
            "required": ["id", "name", "password"],
            "properties": {
                "id": { "type": "integer", "readOnly": true },
                "name": { "type": "string" },
                "password": { "type": "string", "writeOnly": true },
                "made": { "$ref": "#/s/Time" },
            },
            "example": { "id": 7, "name": "Bưởi", "password": "x", "made": "2026-01-01T00:00:00Z" },
        },
        "s": { "Time": { "type": "string", "readOnly": true } },
    });
    assert_eq!(
        sample_as(&document, Side::Request, false),
        json!({ "name": "Bưởi", "password": "x" })
    );
    assert_eq!(
        sample_as(&document, Side::Response, false),
        json!({ "id": 7, "name": "Bưởi", "made": "2026-01-01T00:00:00Z" })
    );
}

#[test]
fn parts_of_all_of_are_joined() {
    let schemas = json!({
        "Pet": {
            "type": "object", "required": ["kind"], "discriminator": { "propertyName": "kind" },
            "properties": { "kind": { "type": "string" }, "age": { "type": "integer" } },
        },
        "Dog": { "allOf": [
            { "$ref": "#/s/Pet" },
            { "type": "object", "properties": { "age": { "minimum": 3 }, "bark": { "type": "boolean" } } },
        ] },
    });
    assert_eq!(
        sample_with(json!({ "$ref": "#/s/Dog" }), schemas),
        json!({ "kind": "Dog", "age": 3, "bark": true })
    );
}

#[test]
fn a_branch_that_makes_the_whole_value_valid_is_chosen() {
    let schemas = json!({
        "Cat": { "type": "object", "required": ["type", "claws"], "properties": { "type": { "enum": ["cat"] }, "claws": { "type": "integer" } } },
        "Dog": { "type": "object", "required": ["type"], "properties": { "type": { "enum": ["dog"] } } },
        "Any": { "oneOf": [{ "$ref": "#/s/Cat" }, { "$ref": "#/s/Dog" }] },
        "Tagged": {
            "oneOf": [{ "$ref": "#/s/A" }, { "$ref": "#/s/B" }],
            "discriminator": { "propertyName": "t", "mapping": { "loại-a": "#/s/A" } },
        },
        "A": { "type": "object", "properties": { "t": { "type": "string" } } },
        "B": { "type": "object", "required": ["b"], "properties": { "t": { "type": "string" }, "b": { "type": "string" } } },
    });
    assert_eq!(
        sample_with(json!({ "$ref": "#/s/Any" }), schemas.clone()),
        json!({ "type": "cat", "claws": 1 })
    );
    assert_eq!(
        sample_with(json!({ "$ref": "#/s/Tagged" }), schemas),
        json!({ "t": "loại-a" })
    );
    // The first branch matches both, so it fails `oneOf`; the next matches only one.
    assert_eq!(
        sample(
            json!({ "oneOf": [{ "type": "number" }, { "type": "integer" }, { "type": "string" }] })
        ),
        1.5
    );
    assert_eq!(
        sample(json!({ "anyOf": [{ "type": "null" }, { "type": "string" }] })),
        "string"
    );
    sample(json!({
        "type": "object", "properties": { "a": { "type": "string" }, "b": { "type": "string" } },
        "not": { "required": ["c"] }, "oneOf": [{ "required": ["a"] }, { "required": ["b"], "not": { "required": ["a"] } }],
    }));
}

#[test]
fn an_optional_field_that_can_never_be_complete_is_left_out() {
    let chat = json!({ "type": "object", "required": ["id"], "properties": {
        "id": { "type": "integer" }, "pinned": { "$ref": "#/s/Message" },
    }});
    let message = json!({ "type": "object", "required": ["chat"], "properties": {
        "chat": { "$ref": "#/s/Chat" },
    }});
    let schemas = json!({ "Chat": chat, "Message": message });
    assert_eq!(
        sample_with(json!({ "$ref": "#/s/Chat" }), schemas),
        json!({ "id": 1 })
    );
}

#[test]
fn schemas_that_mention_themselves_come_to_an_end() {
    let schemas = json!({
        "Node": { "type": "object", "properties": {
            "name": { "type": "string" },
            "parent": { "$ref": "#/s/Node" },
            "children": { "type": "array", "items": { "$ref": "#/s/Node" } },
        } },
        "Expr": { "oneOf": [{ "$ref": "#/s/Add" }, { "type": "integer" }] },
        "Add": { "type": "object", "required": ["left"], "properties": { "left": { "$ref": "#/s/Expr" } } },
        "Loop": { "allOf": [{ "$ref": "#/s/Loop" }, { "type": "string" }] },
    });
    let root = |name: &str| json!({ "$ref": format!("#/s/{name}") });
    assert_eq!(
        sample_with(root("Node"), schemas.clone()),
        json!({ "name": "string", "children": [] })
    );
    assert_eq!(
        sample_with(root("Expr"), schemas.clone()),
        json!({ "left": 1 })
    );
    assert_eq!(sample_with(root("Loop"), schemas), "string");
}

#[test]
fn schemas_that_repeat_each_other_are_checked_in_time() {
    let names: Vec<String> = (0..12).map(|at| format!("S{at}")).collect();
    let all: Vec<Json> = names
        .iter()
        .map(|name| json!({ "$ref": format!("#/s/{name}") }))
        .collect();
    let schemas: serde_json::Map<_, _> = names
        .iter()
        .map(|name| {
            (
                name.clone(),
                json!({ "type": "object", "allOf": all, "properties": { "next": all[0] } }),
            )
        })
        .collect();
    sample_with(all[0].clone(), schemas.into());
}

#[test]
fn required_fields_that_repeat_each_other_do_not_grow_without_end() {
    let next = |at: usize| json!({ "$ref": format!("#/s/S{}", at % 60) });
    let schemas: serde_json::Map<_, _> = (0..60)
        .map(|at| {
            let schema = json!({ "type": "object", "required": ["a", "b"], "properties": {
                "a": { "oneOf": [next(at + 1), next(at + 7)] },
                "b": { "anyOf": [next(at + 3), { "type": "integer" }] },
            } });
            (format!("S{at}"), schema)
        })
        .collect();
    let document = json!({ "root": next(0), "s": schemas }).to_string();
    let folder = Folder::new(&[("a.json", &document)]);
    let files = Files::load(folder.bytes("a.json"), &folder).unwrap();
    let schemas = Schemas::new(Refs::new(&files));
    let root = files.root().get("root").unwrap();
    let value = Sampler::new(&schemas, Side::Request, false).sample(root);
    assert!(value["b"].is_object() || value["b"].is_number(), "{value}");
}

#[test]
fn a_schema_that_doubles_at_every_step_stays_small() {
    let mut schemas = serde_json::Map::new();
    for level in 0..60 {
        let next = json!({ "$ref": format!("#/s/L{}", level + 1) });
        let fields: serde_json::Map<_, _> =
            (0..10).map(|at| (format!("f{at}"), next.clone())).collect();
        schemas.insert(
            format!("L{level}"),
            json!({ "type": "object", "properties": fields }),
        );
    }
    let value = sample_with(json!({ "$ref": "#/s/L0" }), schemas.into());
    assert!(
        value.to_string().len() < 20_000,
        "{}",
        value.to_string().len()
    );
}

#[test]
fn names_of_types_can_stand_for_the_data() {
    let document = json!({ "root": { "type": "object", "properties": {
        "a": { "type": "string", "example": "x" },
        "b": { "type": "integer" },
        "c": { "type": "string", "format": "date-time" },
        "d": { "type": "array", "items": { "type": "boolean" } },
    } } });
    assert_eq!(
        sample_as(&document, Side::Request, true),
        json!({ "a": "<string>", "b": "<integer>", "c": "<date-time>", "d": ["<boolean>"] })
    );
}

#[test]
fn a_mismatch_says_where() {
    let folder = Folder::new(&[(
        "a.yaml",
        "type: object\nproperties:\n  items: {type: array, items: {type: object, required: [id]}}\n",
    )]);
    let files = Files::load(folder.bytes("a.yaml"), &folder).unwrap();
    let schemas = Schemas::new(Refs::new(&files));
    let value = json!({ "items": [{ "id": 1 }, {}] });
    let error = schemas
        .check(&value, files.root(), Side::Response)
        .unwrap_err();
    assert_eq!(error.path, ["items", "1", "id"]);
    assert_eq!(error.rule, "required");
}
