use s1post_exchange::{CurlRequests, Unreadable, read_curl};
use s1post_store::RequestDoc;
use serde::{Deserialize, Serialize};
use serde_json::json;
use ts_rs::TS;

use crate::{ApiError, ctx::Ctx, route::Route};

pub(crate) fn routes() -> Vec<Route> {
    vec![Route::new("curl.parse", parse)]
}

#[derive(Deserialize, TS)]
struct ParseCurl {
    text: String,
}

#[derive(Serialize, TS)]
struct ParsedCurl {
    requests: Vec<RequestDoc>,
    notes: Vec<CurlNote>,
}

/// What could not be converted, or the user has to finish by hand.
#[derive(Serialize, TS)]
struct CurlNote {
    /// For example `command 2`. Empty when there is one command.
    place: String,
    text: String,
}

async fn parse(_: Ctx, params: ParseCurl) -> Result<ParsedCurl, ApiError> {
    let read = tokio::task::spawn_blocking(move || read_curl(&params.text)).await?;
    let CurlRequests { requests, notes } = read.map_err(explain)?;
    let notes = notes.into_iter().map(|note| CurlNote {
        place: note.place,
        text: note.text,
    });
    Ok(ParsedCurl {
        requests,
        notes: notes.collect(),
    })
}

fn explain(problem: Unreadable) -> ApiError {
    let Some((line, column)) = problem.at else {
        return ApiError::refused(problem.message);
    };
    ApiError {
        detail: Some(json!({ "line": line, "column": column })),
        ..ApiError::refused(format!("line {line}, column {column}: {}", problem.message))
    }
}
