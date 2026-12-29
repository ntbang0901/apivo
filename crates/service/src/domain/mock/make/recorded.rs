//! Examples made from send history and from a mock's log.

use std::collections::BTreeMap;

use apivo_mock::CallRecord;
use apivo_runner::{MASK, Redactor};
use apivo_store::{
    BodyDoc, BodyKind, Doc, ExampleDoc, ExampleRequest, ExampleResponse, Field, Place, RequestDoc,
    StoreError, Workspace, new_id,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{BASE, add_collection, example_of, refused};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::{
        mock::{past, plan, point::bases_of},
        request::report::SendReport,
    },
};

/// Longer bodies are not copied into examples: workspace files also go through Git.
const LARGEST_EXAMPLE: usize = 1 << 20;

/// A send in history, with secrets masked.
struct Sent {
    request: RequestDoc,
    response: ExampleResponse,
    environment: Option<String>,
}

/// `None` when the send got no response or the body is gone.
fn sent(ctx: &Ctx, id: i64, redactor: &Redactor) -> Result<Option<Sent>, ApiError> {
    let Some(detail) = ctx.db().history_detail(&ctx.space()?.id, id)? else {
        return Ok(None);
    };
    let request: RequestDoc = serde_json::from_value(detail.request)?;
    let report: SendReport = serde_json::from_value(detail.report)?;
    let Some(response) = report.response else {
        return Ok(None);
    };
    let body = ctx.db().history_body(id)?.unwrap_or_default();
    if body.is_empty() && response.size > 0 || body.len() > LARGEST_EXAMPLE {
        return Ok(None);
    }
    let Ok(text) = String::from_utf8(body) else {
        return Ok(None);
    };
    // A server may echo auth header values in the body.
    let mut redactor = redactor.clone();
    for pair in &response.headers {
        if redactor.field(&pair.name, &pair.value) != pair.value {
            redactor.hide(&pair.value);
        }
    }
    let headers = response
        .headers
        .iter()
        .map(|pair| Field::new(&pair.name, redactor.field(&pair.name, &pair.value)))
        .collect();
    Ok(Some(Sent {
        request,
        response: ExampleResponse {
            status: response.status,
            reason: response.reason,
            headers,
            body: redactor.body(&text),
            ..ExampleResponse::default()
        },
        environment: report.environment,
    }))
}

fn request_part(request: &RequestDoc) -> ExampleRequest {
    ExampleRequest {
        method: request.method.clone(),
        url: request.url.clone(),
        params: request.params.clone(),
        path_params: request.path_params.clone(),
        headers: request.headers.clone(),
        body: request.body.clone(),
    }
}

/// The path after the base address.
pub(super) fn path_of(address: &str) -> &str {
    let base = bases_of(address).map_or(0, str::len);
    let path = &address.trim()[base..];
    if path.is_empty() { "/" } else { path }
}

async fn all_secrets(ctx: &Ctx) -> Result<Redactor, ApiError> {
    let mut redactor = Redactor::new();
    ctx.learn_every_secret(&mut redactor).await?;
    Ok(redactor)
}

/// Sends with the same method and path become several examples of one request.
pub(super) async fn from_sends(
    ctx: &Ctx,
    ids: Vec<i64>,
) -> Result<(String, Option<String>), ApiError> {
    let redactor = all_secrets(ctx).await?;
    let (requests, environment) = ctx
        .blocking(move |ctx| {
            let mut found: Vec<RequestDoc> = vec![];
            let mut places = BTreeMap::new();
            let mut environment = None;
            // Oldest first, so examples are in the order sent.
            let mut ids = ids;
            ids.sort_unstable();
            for id in ids {
                let Some(one) = sent(ctx, id, &redactor)? else {
                    continue;
                };
                environment = environment.or(one.environment);
                let request = one.request;
                let path = path_of(&request.url).to_owned();
                let key = (request.method.clone(), path.clone());
                let at = *places.entry(key).or_insert_with(|| {
                    let name = if request.name.trim().is_empty() {
                        format!("{} {path}", request.method)
                    } else {
                        request.name.clone()
                    };
                    found.push(RequestDoc {
                        name,
                        examples: vec![],
                        scripts: Default::default(),
                        auth: None,
                        link: None,
                        ..request.clone()
                    });
                    found.len() - 1
                });
                let number = found[at].examples.len() + 1;
                found[at].examples.push(ExampleDoc {
                    id: new_id(),
                    name: format!("{} take {number}", one.response.status),
                    request: Some(request_part(&request)),
                    response: one.response,
                    ..ExampleDoc::default()
                });
            }
            Ok((found, environment))
        })
        .await?;
    if requests.is_empty() {
        return Err(ApiError::refused(
            "none of these sends has a text response left to use as an example. Send again, then \
             build the mock",
        ));
    }
    let collection = add_collection(ctx, "API from history".into(), requests).await?;
    Ok((collection, environment))
}

#[derive(Serialize, TS)]
pub(in crate::domain::mock) struct MadeFromCall {
    item: String,
    example: String,
}

#[derive(Deserialize, TS)]
pub(in crate::domain::mock) struct FromCall {
    #[ts(type = "number")]
    run: i64,
    #[ts(type = "number")]
    seq: u64,
}

fn add_example(
    files: &mut Workspace,
    item: &str,
    example: ExampleDoc,
) -> Result<MadeFromCall, StoreError> {
    let mut doc = files.get(item)?.doc.as_ref().clone();
    let Doc::Request(request) = &mut doc else {
        return Err(refused("only requests have examples"));
    };
    let id = example.id.clone();
    request.examples.push(example);
    files.save(item, doc, None)?;
    Ok(MadeFromCall {
        item: item.to_owned(),
        example: id,
    })
}

fn example_from_call(call: &CallRecord, request: &RequestDoc, matched: bool) -> ExampleDoc {
    let detail = call.detail.clone().unwrap_or_default();
    let mut response = ExampleResponse {
        status: 200,
        headers: vec![Field::new(
            "Content-Type",
            "application/json; charset=utf-8",
        )],
        body: "{}".into(),
        ..ExampleResponse::default()
    };
    // Status 0 means the mock closed or held the connection, with nothing to copy.
    if matched && call.status > 0 {
        response.status = call.status;
        response.body = detail.response.body;
        response.base64 = detail.response.base64;
        // The log keeps only the head of a long body, and the example must say so.
        response.cut = detail.response.cut;
        response.headers = detail
            .response
            .headers
            .iter()
            // Headers the mock added when answering, and masked ones, would only return dots.
            .filter(|(name, value)| {
                !name.to_ascii_lowercase().starts_with("access-control-")
                    && !name.eq_ignore_ascii_case(apivo_mock::MOCK_HEADER)
                    && !name.eq_ignore_ascii_case(apivo_mock::EARLIER_MOCK_HEADER)
                    && !name.eq_ignore_ascii_case("vary")
                    && !value.contains(MASK)
            })
            .map(|(name, value)| Field::new(name, value))
            .collect();
    }
    ExampleDoc {
        id: new_id(),
        name: format!("{} from the log", response.status),
        request: Some(request_part(request)),
        response,
        ..ExampleDoc::default()
    }
}

/// A logged call becomes an example, so the mock can answer the next one.
pub(in crate::domain::mock) async fn example_from(
    ctx: Ctx,
    params: FromCall,
) -> Result<MadeFromCall, ApiError> {
    let (call, run) = ctx
        .blocking(move |ctx| past::found(ctx, params.run, params.seq))
        .await?;
    let (plan, _) = plan::build(&ctx, &run.owner).await?;
    let matched = call.example.clone();
    let item = match &matched {
        Some(example) => Some(example.request.clone()),
        None => plan
            .request_for(&call.method, &call.path)
            .map(str::to_owned),
    };
    let mut request = past::request_of(&call, run.port);
    request.url = format!("{{{{{BASE}}}}}{}", path_of(&request.url));
    let example = example_from_call(&call, &request, matched.is_some());
    let collection = plan.collection.clone();
    ctx.files(move |files| {
        let item = match item.filter(|id| files.get(id).is_ok()) {
            Some(item) => item,
            None => {
                let base = base_of(files, &collection);
                let path = path_of(&request.url).to_owned();
                let inside = Place {
                    parent: Some(collection),
                    index: None,
                };
                files.add(
                    Doc::Request(Box::new(RequestDoc {
                        url: format!("{base}{path}"),
                        headers: vec![],
                        body: BodyDoc {
                            kind: BodyKind::None,
                            ..BodyDoc::default()
                        },
                        ..request.clone()
                    })),
                    &inside,
                )?
            }
        };
        add_example(files, &item, example)
    })
    .await
}

/// The base address the collection uses.
fn base_of(files: &Workspace, collection: &str) -> String {
    let first = files.tree(collection).ok().and_then(|tree| {
        let mut waiting = vec![tree];
        while let Some(tree) = waiting.pop() {
            if let Doc::Request(request) = tree.doc.as_ref()
                && let Some(base) = bases_of(&request.url)
            {
                return Some(base.to_owned());
            }
            waiting.extend(tree.children.into_iter().rev());
        }
        None
    });
    first.unwrap_or_else(|| format!("{{{{{BASE}}}}}"))
}

#[derive(Deserialize, TS)]
pub(in crate::domain::mock) struct ForRequest {
    request: String,
}

/// The first example of a request: the latest send, otherwise a 200 example to edit.
pub(in crate::domain::mock) async fn example(
    ctx: Ctx,
    params: ForRequest,
) -> Result<MadeFromCall, ApiError> {
    let redactor = all_secrets(&ctx).await?;
    let item = params.request.clone();
    let last = ctx
        .blocking(move |ctx| {
            let filter = apivo_local::HistoryFilter {
                item: Some(item),
                limit: Some(20),
                ..Default::default()
            };
            for entry in ctx.db().history(&ctx.space()?.id, &filter)? {
                if let Some(found) = sent(ctx, entry.id, &redactor)? {
                    return Ok(Some(found));
                }
            }
            Ok(None)
        })
        .await?;
    let example = match last {
        Some(one) => ExampleDoc {
            id: new_id(),
            name: format!("{} from the latest send", one.response.status),
            request: Some(request_part(&one.request)),
            response: one.response,
            ..ExampleDoc::default()
        },
        None => example_of(
            "Example".into(),
            200,
            "{}".into(),
            "application/json; charset=utf-8",
        ),
    };
    ctx.files(move |files| add_example(files, &params.request, example))
        .await
}

#[cfg(test)]
mod tests {
    use super::path_of;

    #[test]
    fn the_path_is_what_follows_the_base_address() {
        assert_eq!(path_of("{{baseUrl}}/a/b"), "/a/b");
        assert_eq!(path_of("https://api.vn"), "/");
    }
}
