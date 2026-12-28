use serde_json::json;

use super::*;

/// Parameters and address of the only request at `path`.
fn request_of(path: &str, params: Value, options: Value) -> RequestDoc {
    let bundle = import_json(
        json!({ "openapi": "3.0.3", "paths": { path: { "get": { "parameters": params } } } }),
        options,
    );
    requests(&bundle)[0].clone()
}

#[test]
fn arrays_and_objects_follow_style_and_explode() {
    let list = json!({ "type": "array", "items": { "type": "string" }, "example": ["a", "b"] });
    let map = json!({ "type": "object", "example": { "x": 1, "y": { "z": [true] } } });
    let param = |place: &str, style: &str, explode: bool, schema: &Value| json!({ "name": "p", "in": place, "required": true, "style": style, "explode": explode, "schema": schema });
    for (style, explode, schema, expected) in [
        ("form", true, &list, vec!["p=a", "p=b"]),
        ("form", false, &list, vec!["p=a,b"]),
        ("spaceDelimited", false, &list, vec!["p=a b"]),
        ("pipeDelimited", false, &list, vec!["p=a|b"]),
        ("form", true, &map, vec!["x=1", "y={\"z\":[true]}"]),
        ("form", false, &map, vec!["p=x,1,y,{\"z\":[true]}"]),
        ("deepObject", true, &map, vec!["p[x]=1", "p[y][z][0]=true"]),
    ] {
        let request = request_of(
            "/a",
            json!([param("query", style, explode, schema)]),
            json!({}),
        );
        assert_eq!(rows(&request.params), expected, "{style} {explode}");
    }
    let flat = json!({ "type": "object", "example": { "x": 1, "y": 2 } });
    for (style, explode, schema, expected) in [
        ("simple", false, &list, "p=a,b"),
        ("simple", true, &flat, "p=x=1,y=2"),
        ("label", false, &list, "p=.a,b"),
        ("label", true, &list, "p=.a.b"),
        ("matrix", false, &list, "p=;p=a,b"),
        ("matrix", true, &list, "p=;p=a;p=b"),
        ("matrix", true, &flat, "p=;x=1;y=2"),
    ] {
        let request = request_of(
            "/{p}",
            json!([param("path", style, explode, schema)]),
            json!({}),
        );
        assert_eq!(rows(&request.path_params), [expected], "{style} {explode}");
    }
}

#[test]
fn optional_params_wait_until_they_are_wanted() {
    let params = json!([
        { "name": "bắt buộc", "in": "query", "required": true, "schema": { "type": "integer" } },
        { "name": "sort", "in": "query", "description": "Thứ tự", "deprecated": true,
          "schema": { "type": "string", "enum": ["tăng", "giảm"] } },
        { "name": "filter", "in": "query", "content": { "application/json": { "example": { "a": 1 } } } },
        { "name": "X-Trace", "in": "header", "schema": { "type": "string", "format": "uuid" } },
        { "name": "Content-Type", "in": "header", "required": true },
        { "name": "sid", "in": "cookie", "required": true, "example": "1" },
        { "name": "lang", "in": "cookie", "required": true, "example": "vi" },
        { "name": "theme", "in": "cookie", "example": "tối" },
    ]);
    let request = request_of("/a", params.clone(), json!({}));
    assert_eq!(
        rows(&request.params),
        ["bắt buộc=1", "sort=tăng (off)", "filter={\"a\":1} (off)"]
    );
    assert_eq!(
        request.params[1].description,
        "Deprecated. Thứ tự (tăng | giảm)"
    );
    assert_eq!(
        rows(&request.headers),
        [
            "X-Trace=123e4567-e89b-42d3-a456-426614174000 (off)",
            "Cookie=sid=1; lang=vi",
            "Cookie=theme=tối (off)",
        ]
    );
    let request = request_of("/a", params, json!({ "optionalParams": true }));
    assert!(
        request
            .params
            .iter()
            .chain(&request.headers)
            .all(|row| row.enabled)
    );
}

#[test]
fn names_of_types_take_the_place_of_data() {
    let params = json!([
        { "name": "id", "in": "path", "example": 9, "schema": { "type": "integer" } },
        { "name": "q", "in": "query", "schema": { "type": "string", "enum": ["a"] } },
    ]);
    let request = request_of("/{id}", params, json!({ "samples": "types" }));
    assert_eq!(rows(&request.path_params), ["id=<integer>"]);
    assert_eq!(rows(&request.params), ["q=<string> (off)"]);
}

#[test]
fn every_kind_of_address_can_be_written() {
    let param = |name: &str| json!({ "name": name, "in": "path", "example": "1", "schema": { "type": "string" } });
    let paths = json!({
        "/a/{b.c}/{d}.json": { "get": { "parameters": [param("b.c"), param("d")] } },
        "/v1/{name}:cancel": { "get": { "parameters": [param("name")] } },
        "/x-{name}/{không khai}": { "get": { "parameters": [param("name")] } },
        "/q?kind=big&id={d}&flag#two": { "get": { "parameters": [param("d")] } },
        "thiếu-gạch": { "get": {} },
        "/": { "get": {} },
    });
    let document = json!({ "openapi": "3.0.3", "paths": paths });
    let bundle = import_json(document, json!({ "folders": "none" }));
    let addresses: Vec<_> = requests(&bundle)
        .iter()
        .map(|one| one.url.clone())
        .collect();
    assert_eq!(
        addresses,
        [
            "{{baseUrl}}/a/:b_c/:d.json",
            "{{baseUrl}}/v1/{{name}}:cancel",
            "{{baseUrl}}/x-{{name}}/:không_khai",
            "{{baseUrl}}/q",
            "{{baseUrl}}/thiếu-gạch",
            "{{baseUrl}}/",
        ]
    );
    let found = requests(&bundle);
    assert_eq!(rows(&found[0].path_params), ["b_c=1", "d=1"]);
    assert_eq!(rows(&found[3].params), ["kind=big", "id={{d}}", "flag=∅"]);
    let variables = &collection(&bundle).variables;
    let names: Vec<_> = variables.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["baseUrl", "name", "d"]);
    let notes = notes(&bundle);
    assert!(
        notes.iter().any(|note| note.contains("{không khai}")),
        "{notes:?}"
    );
}
