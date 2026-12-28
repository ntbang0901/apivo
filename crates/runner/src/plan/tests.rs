use s1post_core::Auth;
use s1post_model::Extra;
use serde_json::json;

use super::*;

fn script(listen: Listen, source: &str) -> Event {
    Event {
        listen,
        source: source.to_owned(),
        disabled: false,
        extra: Extra::new(),
    }
}

fn settings(value: serde_json::Value) -> Settings {
    Settings(value.as_object().unwrap().clone())
}

fn item(name: &str) -> Item {
    Item {
        name: name.to_owned(),
        ..Item::default()
    }
}

fn folder(name: &str, nodes: Vec<Node>) -> Folder {
    Folder {
        name: name.to_owned(),
        nodes,
        ..Folder::default()
    }
}

fn node(item: Item) -> Node {
    Node::Item(Box::new(item))
}

/// C ─ F ─ G ─ sâu, F ─ a, a, X (a second folder named F at the end)
fn sample() -> Collection {
    let mut deep = item("sâu");
    deep.events = vec![script(Listen::Test, "của request")];
    deep.settings = settings(json!({"strictSSL": false}));
    let mut inner = folder("G", vec![node(deep)]);
    inner.events = vec![script(Listen::Test, "của G")];
    let mut outer = folder("F", vec![Node::Folder(inner), node(item("a"))]);
    outer.id = Some("folder-id".to_owned());
    outer.auth = Some(Auth::new("basic"));
    outer.settings = settings(json!({"strictSSL": true, "maxRedirects": 3}));
    let mut last = item("a");
    last.id = Some("id-a".to_owned());
    last.request.auth = Some(Auth::new("noauth"));
    Collection {
        name: "C".to_owned(),
        nodes: vec![
            Node::Folder(outer),
            node(last),
            Node::Folder(folder("F", vec![node(item("X"))])),
        ],
        events: vec![
            script(Listen::PreRequest, "trước"),
            script(Listen::Test, "của C"),
            script(Listen::Test, "  \n"),
            script(Listen::Other("onIncomingMessage".to_owned()), "khác"),
        ],
        auth: Some(Auth::new("bearer")),
        settings: settings(json!({"maxRedirects": 1, "followRedirects": false})),
        ..Collection::default()
    }
}

fn names(steps: &[Step], chosen: &[usize]) -> Vec<String> {
    chosen
        .iter()
        .map(|&index| {
            let info = &steps[index].info;
            format!("{}/{}", info.parents[1..].join("/"), info.name)
        })
        .collect()
}

fn only(keys: &[&str]) -> Selection {
    Selection::Only(keys.iter().map(|key| (*key).to_owned()).collect())
}

fn chosen(selection: &Selection) -> Vec<String> {
    let plan = Plan::new(&sample());
    let steps = &plan.steps;
    names(steps, &select(&plan, selection).unwrap().0)
}

#[test]
fn scripts_run_from_collection_down_to_request() {
    let plan = Plan::new(&sample());
    let steps = &plan.steps;
    let deep = &steps[0];
    let listed: Vec<_> = deep
        .scripts
        .iter()
        .map(|script| (script.phase, &*script.source, script.owner.as_str()))
        .collect();
    assert_eq!(
        listed,
        [
            (Phase::PreRequest, "trước", "C"),
            (Phase::Test, "của C", "C"),
            (Phase::Test, "của G", "G"),
            (Phase::Test, "của request", "sâu"),
        ]
    );
    assert_eq!(deep.info.parents, ["C", "F", "G"]);
}

#[test]
fn nearest_level_wins_for_auth_and_settings() {
    let plan = Plan::new(&sample());
    let steps = &plan.steps;
    assert_eq!(steps[0].inherited_auth.as_ref().unwrap().kind, "basic");
    assert_eq!(steps[2].inherited_auth.as_ref().unwrap().kind, "bearer");
    assert_eq!(steps[2].request.auth.as_ref().unwrap().kind, "noauth");
    assert_eq!(
        serde_json::Value::Object(steps[0].settings.0.clone()),
        json!({"maxRedirects": 3, "followRedirects": false, "strictSSL": false})
    );
}

#[test]
fn every_request_has_a_unique_id() {
    let plan = Plan::new(&sample());
    let steps = &plan.steps;
    let mut ids: Vec<_> = steps.iter().map(|step| step.info.id.clone()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 4);
}

#[test]
fn a_result_leads_back_to_its_request() {
    let mut collection = sample();
    // A request duplicated in the file gives two requests with one ID.
    collection.nodes.extend(collection.nodes.clone());
    let items = items(&collection);
    let steps = Plan::new(&collection).steps;
    assert_eq!(steps.len(), items.len());
    for (index, step) in steps.iter().enumerate() {
        assert_eq!(step.info.index, index);
        let item = items[index];
        assert_eq!(item.name, step.info.name);
        assert_eq!(item.request, step.request);
    }
}

#[test]
fn selects_by_id_name_or_path_in_collection_order() {
    assert_eq!(chosen(&Selection::All), ["F/G/sâu", "F/a", "/a", "F/X"]);
    assert_eq!(
        chosen(&only(&["id-a", "folder-id"])),
        ["F/G/sâu", "F/a", "/a"]
    );
    assert_eq!(chosen(&only(&["G"])), ["F/G/sâu"]);
    assert_eq!(chosen(&only(&["F/a"])), ["F/a"]);
    assert_eq!(chosen(&only(&["F/G/sâu", "G"])), ["F/G/sâu"]);
}

#[test]
fn takes_the_first_of_equal_names_and_says_so() {
    let plan = Plan::new(&sample());
    let steps = &plan.steps;
    let (found, notes) = select(&plan, &only(&["F"])).unwrap();
    assert_eq!(names(steps, &found), ["F/G/sâu", "F/a"]);
    assert_eq!(notes.len(), 1);
    assert!(
        notes[0].contains("2 places are named \"F\""),
        "{}",
        notes[0]
    );
    assert!(select(&plan, &only(&["G"])).unwrap().1.is_empty());
}

#[test]
fn an_empty_folder_is_a_valid_choice() {
    let mut collection = sample();
    collection
        .nodes
        .insert(1, Node::Folder(folder("trống", vec![])));
    let plan = Plan::new(&collection);
    let (found, notes) = select(&plan, &only(&["trống", "X"])).unwrap();
    assert_eq!(names(&plan.steps, &found), ["F/X"]);
    assert_eq!(notes, ["folder \"trống\" has no requests"]);
    assert!(select(&plan, &only(&["trống"])).unwrap().0.is_empty());
}

#[test]
fn inherited_auth_remembers_where_it_was_declared() {
    let steps = Plan::new(&sample()).steps;
    let owners: Vec<_> = steps.iter().map(|step| step.auth_owner.as_str()).collect();
    assert_eq!(owners, ["/0", "/0", "", ""]);
}

#[test]
fn keeps_the_written_order_when_asked() {
    let keys = vec!["X".to_owned(), "id-a".to_owned(), "X".to_owned()];
    assert_eq!(chosen(&Selection::InOrder(keys)), ["F/X", "/a", "F/X"]);
}

#[test]
fn rejects_unknown_names_and_empty_collections() {
    let plan = Plan::new(&sample());
    let error = select(&plan, &only(&["a", "không có"])).unwrap_err();
    assert_eq!(error, PlanError::NotFound("không có".to_owned()));
    assert_eq!(
        select(&Plan::default(), &Selection::All).unwrap_err(),
        PlanError::Empty
    );
}

#[test]
fn next_request_prefers_id_then_the_last_equal_name() {
    let plan = Plan::new(&sample());
    let steps = &plan.steps;
    let all = [0, 1, 2, 3];
    assert_eq!(find_next(steps, &all, "id-a"), Some(2));
    assert_eq!(find_next(steps, &all, "a"), Some(2));
    assert_eq!(find_next(steps, &[0, 1], "a"), Some(1));
    assert_eq!(find_next(steps, &[0, 1], "X"), None);
    assert_eq!(count_named(steps, &all, "a"), 2);
    // Running one request twice is not a duplicate name.
    assert_eq!(count_named(steps, &[3, 3], "X"), 1);
}

#[test]
fn an_empty_name_never_means_a_nameless_request() {
    let collection = Collection {
        nodes: vec![node(item(""))],
        ..Collection::default()
    };
    assert_eq!(find_next(&Plan::new(&collection).steps, &[0], ""), None);
}

#[test]
fn tells_how_many_requests_will_run() {
    let count = |selection| places(&sample(), &selection).map(|places| places.len());
    assert_eq!(count(Selection::All), Ok(4));
    assert_eq!(count(only(&["G"])), Ok(1));
    assert_eq!(
        count(only(&["Z"])),
        Err(PlanError::NotFound("Z".to_owned()))
    );
}
