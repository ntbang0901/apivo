use s1post_store::{Doc, merge};
use serde_json::{Value, json};

fn doc(change: Value) -> Doc {
    let mut whole = json!({
        "kind": "request",
        "name": "List books",
        "method": "GET",
        "url": "{{host}}/books",
        "headers": [
            { "name": "Accept", "value": "application/json" },
            { "name": "X-Client", "value": "s1post" },
            { "name": "X-Trace", "value": "1" }
        ],
        "body": { "type": "json", "text": "{}" },
        "x-team": { "owner": "An" }
    });
    for (key, value) in change.as_object().unwrap() {
        whole[key] = value.clone();
    }
    serde_json::from_value(whole).unwrap()
}

/// The merged result at one key, and the places that clashed.
fn merged(mine: Value, theirs: Value, key: &str) -> (Value, Vec<String>) {
    let result = merge(&doc(json!({})), &doc(mine), &doc(theirs)).unwrap();
    let whole = serde_json::to_value(result.doc).unwrap();
    (whole[key].clone(), result.conflicts)
}

fn row(name: &str, value: &str) -> Value {
    json!({ "name": name, "value": value })
}

fn names(list: &Value) -> Vec<&str> {
    let rows = list.as_array().unwrap().iter();
    rows.map(|row| row["name"].as_str().unwrap()).collect()
}

#[test]
fn edits_to_different_parts_are_joined() {
    let mine = doc(json!({ "body": { "type": "json", "text": "{\"giá\": 9007199254740993}" } }));
    let theirs = doc(json!({ "url": "{{host}}/v2/books", "x-team": { "owner": "Bình 📚" } }));
    let result = merge(&doc(json!({})), &mine, &theirs).unwrap();
    assert!(result.conflicts.is_empty());
    let wanted = doc(json!({
        "body": { "type": "json", "text": "{\"giá\": 9007199254740993}" },
        "url": "{{host}}/v2/books",
        "x-team": { "owner": "Bình 📚" }
    }));
    assert_eq!(result.doc, wanted);
}

#[test]
fn the_same_part_changed_two_ways_is_reported_and_keeps_mine() {
    let mine = json!({ "url": "{{host}}/a", "method": "POST" });
    let theirs = json!({ "url": "{{host}}/b", "name": "New name" });
    let (url, conflicts) = merged(mine.clone(), theirs.clone(), "url");
    assert_eq!(url, "{{host}}/a");
    assert_eq!(conflicts, ["url"]);
    assert_eq!(merged(mine.clone(), theirs.clone(), "name").0, "New name");
    assert_eq!(merged(mine, theirs, "method").0, "POST");
}

#[test]
fn the_same_change_on_both_sides_is_no_conflict() {
    let change = json!({ "url": "{{host}}/new", "headers": [] });
    let (url, conflicts) = merged(change.clone(), change, "url");
    assert_eq!(url, "{{host}}/new");
    assert!(conflicts.is_empty());
}

/// A linked copy: `own` is the parts written in it.
fn copy(own: Value, mut change: Value) -> Value {
    change["link"] = json!({ "to": "origin", "own": own });
    change
}

#[test]
fn a_part_just_written_here_no_longer_follows_the_origin() {
    let base = doc(copy(json!([]), json!({ "url": "{{host}}/cu" })));
    let theirs = doc(copy(
        json!([]),
        json!({ "url": "{{host}}/origin-new", "method": "PUT", "headers": [] }),
    ));
    let mine = doc(copy(json!(["address"]), json!({ "url": "{{host}}/own" })));
    let result = merge(&base, &mine, &theirs).unwrap();
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
    // The method sits in the same part as the URL, so it is its own too, while headers still follow
    // the original.
    let wanted = copy(
        json!(["address"]),
        json!({ "url": "{{host}}/own", "headers": [] }),
    );
    assert_eq!(result.doc, doc(wanted));

    // Once chosen to be written separately, text that still matches the original is kept.
    let same = doc(copy(json!(["address"]), json!({ "url": "{{host}}/cu" })));
    let result = merge(&base, &same, &theirs).unwrap();
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
    let whole = serde_json::to_value(result.doc).unwrap();
    assert_eq!(whole["url"], "{{host}}/cu");
    assert_eq!(whole["link"]["own"], json!(["address"]));
}

#[test]
fn a_part_written_here_and_in_the_file_is_still_a_conflict() {
    let base = doc(copy(json!([]), json!({})));
    let mine = doc(copy(json!(["address"]), json!({ "url": "{{host}}/a" })));
    let theirs = doc(copy(json!(["address"]), json!({ "url": "{{host}}/b" })));
    let result = merge(&base, &mine, &theirs).unwrap();
    assert_eq!(result.conflicts, ["url"]);
}

#[test]
fn rows_are_matched_by_name() {
    let mine = json!({ "headers": [
        row("Accept", "text/plain"), row("My new one", ""), row("X-Client", "s1post"), row("X-Trace", "1")
    ] });
    let theirs = json!({ "headers": [
        row("Accept", "application/json"), row("X-Client", "other"), row("Last", "2")
    ] });
    let (headers, conflicts) = merged(mine, theirs, "headers");
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(
        names(&headers),
        ["Accept", "My new one", "X-Client", "Last"]
    );
    assert_eq!(headers[0]["value"], "text/plain");
    assert_eq!(headers[2]["value"], "other");
}

#[test]
fn a_new_order_on_one_side_is_kept_and_two_new_orders_collide() {
    let order = |names: [&str; 3]| {
        let value = |name| {
            if name == "Accept" {
                "application/json"
            } else if name == "X-Client" {
                "s1post"
            } else {
                "1"
            }
        };
        json!({ "headers": names.map(|name| row(name, value(name))) })
    };
    let turned = order(["X-Trace", "Accept", "X-Client"]);
    let edited = json!({ "headers": [
        row("Accept", "text/plain"), row("X-Client", "s1post"), row("X-Trace", "1")
    ] });
    for (mine, theirs) in [(&turned, &edited), (&edited, &turned)] {
        let (headers, conflicts) = merged(mine.clone(), theirs.clone(), "headers");
        assert!(conflicts.is_empty());
        assert_eq!(names(&headers), ["X-Trace", "Accept", "X-Client"]);
        assert_eq!(headers[1]["value"], "text/plain");
    }
    let other = order(["X-Client", "X-Trace", "Accept"]);
    assert_eq!(merged(turned, other, "headers").1, ["headers"]);
}

#[test]
fn a_row_edited_here_and_removed_or_renamed_there_is_a_conflict() {
    let edited = json!({ "headers": [
        row("Accept", "text/plain"), row("X-Client", "s1post"), row("X-Trace", "1")
    ] });
    let renamed = |name: &str| {
        json!({ "headers": [
            row(name, "application/json"), row("X-Client", "s1post"), row("X-Trace", "1")
        ] })
    };
    assert_eq!(merged(edited, renamed("One"), "headers").1, ["headers"]);
    assert_eq!(
        merged(renamed("Two"), renamed("One"), "headers").1,
        ["headers"]
    );
}

#[test]
fn rows_with_repeated_names_are_never_guessed() {
    let twice = json!({ "headers": [row("Accept", "a"), row("Accept", "b")] });
    let (headers, conflicts) = merged(twice.clone(), json!({ "url": "x" }), "headers");
    assert_eq!(names(&headers), ["Accept", "Accept"]);
    assert!(conflicts.is_empty());
    let other = json!({ "headers": [row("Accept", "application/json")] });
    assert_eq!(merged(twice, other, "headers").1, ["headers"]);
}

#[test]
fn examples_are_matched_by_id_even_when_names_change_or_repeat() {
    let example = |id: &str, name: &str, body: &str| json!({ "id": id, "name": name, "response": { "body": body } });
    let side = |list: Value| doc(json!({ "examples": list }));
    let base = side(json!([
        example("a", "200 OK", "1"),
        example("b", "200 OK", "2")
    ]));
    let mine = side(json!([
        example("a", "200 OK", "edited"),
        example("b", "200 OK", "2")
    ]));
    let theirs = side(json!([
        example("a", "In stock", "1"),
        example("b", "200 OK", "2"),
        example("c", "New", "3")
    ]));
    let result = merge(&base, &mine, &theirs).unwrap();
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
    let wanted = side(json!([
        example("a", "In stock", "edited"),
        example("b", "200 OK", "2"),
        example("c", "New", "3")
    ]));
    assert_eq!(result.doc, wanted);
}

#[test]
fn bodies_and_auth_of_different_kinds_are_not_mixed() {
    let mine = json!({ "body": { "type": "json", "text": "{\"a\":1}" } });
    let theirs = json!({ "body": { "type": "xml", "text": "{}" } });
    assert_eq!(merged(mine, theirs, "body").1, ["body"]);

    let first = json!({ "auth": { "type": "basic", "username": "an" } });
    let second = json!({ "auth": { "type": "bearer", "token": "{{token}}" } });
    let (auth, conflicts) = merged(first, second, "auth");
    assert_eq!(auth["type"], "basic");
    assert_eq!(conflicts, ["auth"]);
}

#[test]
fn different_parts_of_one_body_are_joined() {
    let mine = json!({ "body": { "type": "json", "text": "new" } });
    let theirs = json!({ "body": { "type": "json", "text": "{}", "query": "{ me }" } });
    let (body, conflicts) = merged(mine, theirs, "body");
    assert!(conflicts.is_empty());
    assert_eq!(
        (&body["text"], &body["query"]),
        (&json!("new"), &json!("{ me }"))
    );
}

#[test]
fn a_kind_changed_on_one_side_only_is_not_a_conflict() {
    let request = doc(json!({}));
    let socket: Doc = serde_json::from_value(json!({
        "kind": "websocket", "name": "Prices", "url": "wss://a.test"
    }))
    .unwrap();
    let mine = merge(&request, &socket, &request).unwrap();
    assert_eq!((mine.doc, mine.conflicts), (socket.clone(), vec![]));
    let theirs = merge(&request, &request, &socket).unwrap();
    assert_eq!((theirs.doc, theirs.conflicts), (socket.clone(), vec![]));
    let edited = doc(json!({ "url": "{{host}}/other" }));
    let both = merge(&request, &edited, &socket).unwrap();
    assert_eq!((both.doc, both.conflicts), (edited, vec!["kind".into()]));
}

#[test]
fn two_sides_editing_different_check_rows_are_joined() {
    let status = json!({ "check": "status", "is": "equals", "value": "200" });
    let time = json!({ "check": "time", "is": "less", "value": "500" });
    let named = |value: &str| json!({ "check": "json", "path": "$.a", "is": "equals", "value": value, "name": "same name" });
    let base = doc(json!({ "checks": [status, time, named("1")] }));
    let with = |status_value: &str, third: &str| {
        let mut status = status.clone();
        status["value"] = status_value.into();
        doc(json!({ "checks": [status, time, named(third)] }))
    };
    let result = merge(&base, &with("201", "1"), &with("200", "2")).unwrap();
    assert!(result.conflicts.is_empty());
    assert_eq!(result.doc, with("201", "2"));
    let clash = merge(&base, &with("201", "1"), &with("202", "1")).unwrap();
    assert_eq!(clash.conflicts, ["checks"]);
}
