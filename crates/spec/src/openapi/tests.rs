use super::*;
use crate::{
    files::Files,
    model::{FlowKind, Place, Scheme, Style},
    testing::Folder,
};

fn with_api(text: &str, look: impl FnOnce(Api, &Files)) {
    let folder = Folder::new(&[("a.yaml", text)]);
    let files = Files::load(folder.bytes("a.yaml"), &folder).unwrap();
    let refs = Refs::new(&files);
    look(read(&refs), &files);
}

#[test]
fn an_operation_takes_what_its_path_declares() {
    with_api(
        "openapi: 3.0.3\n\
         info: {title: Kho, version: 1.10}\n\
         paths:\n  /a/{id}:\n    summary: Chung\n    servers: [{url: https://b.vn}]\n\
         \x20   parameters: [{name: id, in: path}, {name: q, in: query, description: cũ}]\n\
         \x20   get:\n      parameters: [{name: q, in: query, description: mới, required: true}]\n",
        |api, _| {
            assert_eq!((api.title, api.version), ("Kho", "1.10"));
            let operation = &api.operations[0];
            assert_eq!(
                (operation.method.as_str(), operation.summary),
                ("GET", "Chung")
            );
            assert_eq!(operation.servers[0].url, "https://b.vn");
            let params: Vec<_> = operation
                .params
                .iter()
                .map(|param| {
                    (
                        param.name,
                        param.place,
                        param.is_required,
                        param.description,
                    )
                })
                .collect();
            assert_eq!(
                params,
                [
                    ("id", Place::Path, true, ""),
                    ("q", Place::Query, true, "mới")
                ]
            );
        },
    );
}

#[test]
fn only_the_broken_part_is_left_out() {
    with_api(
        "openapi: 3.0.3\npaths:\n  /a:\n    get: hỏng\n    post:\n      parameters:\n\
         \x20       - {name: ok, in: query}\n        - {in: query}\n        - $ref: '#/không/có'\n\
         \x20     responses: {'200': {$ref: '#/thiếu'}, '400': {description: Sai}}\n  /b: 3\n  c: {get: {}}\n",
        |api, files| {
            let names: Vec<_> = api.operations.iter().map(|one| one.path).collect();
            assert_eq!(names, ["/a", "c"]);
            assert_eq!(api.operations[0].params.len(), 1);
            assert_eq!(api.operations[0].responses.len(), 1);
            let shown = |issues: &[Issue]| -> Vec<String> {
                let one = |issue: &Issue| format!("{} ({})", issue.text, files.describe(issue.at));
                issues.iter().map(one).collect()
            };
            assert_eq!(
                shown(&api.operations[0].issues),
                [
                    "parameter 2 was skipped: the name is missing (line 8)",
                    "parameter 3 was skipped: #/không/có is not in the spec (line 9)",
                    "response 200 was skipped: #/thiếu is not in the spec (line 10)",
                ]
            );
            let general = shown(&api.issues);
            assert!(general[0].starts_with("GET /a was skipped"), "{general:?}");
            assert!(general[0].ends_with("(line 4)"), "{general:?}");
            assert_eq!(general.len(), 3);
        },
    );
}

#[test]
fn a_part_of_the_wrong_shape_is_never_dropped_in_silence() {
    with_api(
        "openapi: 3.0.3\npaths:\n  /a:\n    post:\n      parameters: {q: {in: query}}\n\
         \x20     requestBody: hỏng\n      responses: [200]\n      callbacks: 1\n\
         \x20 /b:\n    get:\n      responses: {'200': xong, '204':}\n",
        |api, files| {
            let shown = |at: usize| -> Vec<String> {
                let one = |issue: &Issue| format!("{} ({})", issue.text, files.describe(issue.at));
                api.operations[at].issues.iter().map(one).collect()
            };
            assert_eq!(
                shown(0),
                [
                    "parameters was skipped because it must be a list (line 5)",
                    "the body was left empty because its content is not a mapping (line 6)",
                    "responses was skipped because it must be a mapping (line 7)",
                    "callbacks was skipped because it must be a mapping (line 8)",
                ]
            );
            assert_eq!(
                shown(1),
                ["response 200 was skipped because its content is not a mapping (line 11)"]
            );
            assert_eq!(api.operations[1].responses.len(), 1);
        },
    );
}

#[test]
fn an_operation_written_twice_is_kept_once() {
    with_api(
        "openapi: 3.0.3\npaths:\n  /a:\n    get: {summary: cũ}\n  /b: {get: {}}\n  /a:\n    get: {summary: mới}\n",
        |api, files| {
            let names: Vec<_> = api.operations.iter().map(|one| one.path).collect();
            assert_eq!(names, ["/b", "/a"]);
            assert_eq!(api.operations[1].summary, "mới");
            assert_eq!(
                api.issues[0].text,
                "GET /a is declared twice, the app used the last one"
            );
            assert_eq!(files.describe(api.issues[0].at), "line 7");
        },
    );
}

#[test]
fn what_stands_beside_a_reference_counts() {
    with_api(
        "openapi: 3.1.0\npaths:\n  /a:\n    $ref: '#/components/pathItems/chung'\n\
         \x20   parameters: [{name: q, in: query}]\n    delete: {}\n\
         components:\n  pathItems: {chung: {get: {responses: {'200': {$ref: '#/components/responses/r', description: Riêng}}}}}\n\
         \x20 responses: {r: {description: Chung}}\n",
        |api, _| {
            let methods: Vec<_> = api
                .operations
                .iter()
                .map(|one| (one.method.as_str(), one.params.len()))
                .collect();
            assert_eq!(methods, [("GET", 1), ("DELETE", 1)]);
            assert_eq!(api.operations[0].responses[0].description, "Riêng");
        },
    );
}

#[test]
fn a_lone_item_needs_no_list_around_it() {
    with_api(
        "openapi: 3.0.3\nservers: {url: https://a.vn}\nsecurity: {k: []}\n\
         components: {securitySchemes: {k: {type: http, scheme: bearer, description: Xin ở /me}}}\n\
         paths:\n  /a:\n    post: {requestBody: {content: {application/json: {examples: [{value: 1}, {value: 2}]}}}}\n",
        |api, _| {
            assert_eq!(api.servers[0].url, "https://a.vn");
            assert_eq!(api.security.unwrap().len(), 1);
            assert_eq!(api.schemes[0].description, "Xin ở /me");
            let body = api.operations[0].body.as_ref().unwrap();
            assert_eq!(body.contents[0].examples.len(), 2);
        },
    );
}

#[test]
fn swagger_two_is_read_into_the_same_model() {
    with_api(
        "swagger: '2.0'\nhost: a.vn\nbasePath: /v1\nschemes: [http, https]\n\
         consumes: [application/json]\nproduces: [application/json, application/xml]\n\
         securityDefinitions:\n  o: {type: oauth2, flow: accessCode, authorizationUrl: https://a.vn/a, tokenUrl: https://a.vn/t, scopes: {doc: Đọc}}\n\
         \x20 k: {type: apiKey, in: query, name: key}\n\
         paths:\n  /a:\n    post:\n      parameters:\n\
         \x20       - {name: ids, in: query, type: array, items: {type: integer}, collectionFormat: multi}\n\
         \x20       - {name: b, in: body, schema: {type: object}}\n\
         \x20     responses: {200: {schema: {type: string}, examples: {application/json: {a: 1}}}}\n\
         \x20 /tải:\n    post:\n      parameters: [{name: f, in: formData, type: file, required: true}, {name: t, in: formData, type: string}]\n",
        |api, _| {
            assert_eq!(api.servers[0].url, "https://a.vn/v1");
            let Scheme::OAuth(flows) = &api.schemes[0].kind else {
                panic!()
            };
            assert_eq!(flows[0].kind, FlowKind::AuthorizationCode);
            assert_eq!(flows[0].scopes, ["doc"]);
            let [first, second] = &api.operations[..] else {
                panic!()
            };
            let ids = &first.params[0];
            assert_eq!((ids.style, ids.explodes), (Style::Form, true));
            assert!(ids.schema.unwrap().has("items"));
            let body = first.body.as_ref().unwrap();
            assert_eq!(body.contents[0].media, "application/json");
            let response = &first.responses[0];
            assert_eq!(response.status, "200");
            assert_eq!(response.contents.len(), 2);
            assert_eq!(response.contents[0].examples.len(), 1);
            let form = &second.body.as_ref().unwrap().contents[0];
            assert_eq!(form.media, "multipart/form-data");
            let fields: Vec<_> = form
                .fields
                .iter()
                .map(|one| (one.name, one.is_required))
                .collect();
            assert_eq!(fields, [("f", true), ("t", false)]);
        },
    );
}

#[test]
fn webhooks_callbacks_and_newer_methods_are_found() {
    with_api(
        "openapi: 3.2.0\nwebhooks:\n  đơn mới: {post: {requestBody: {content: {application/json: {}}}}}\n\
         paths:\n  /a:\n    query: {}\n    additionalOperations: {COPY: {}}\n\
         \x20   post:\n      callbacks:\n        xong: {'{$request.body#/url}': {post: {summary: ''}}}\n",
        |api, _| {
            let methods: Vec<_> = api
                .operations
                .iter()
                .map(|one| one.method.as_str())
                .collect();
            assert_eq!(methods, ["QUERY", "POST", "COPY"]);
            assert_eq!(api.webhooks[0].path, "đơn mới");
            let callback = &api.operations[1].callbacks[0];
            assert_eq!(
                (callback.path, callback.summary),
                ("{$request.body#/url}", "xong")
            );
        },
    );
}
