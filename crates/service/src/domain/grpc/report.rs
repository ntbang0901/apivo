//! Turns a call's result into a report for the response pane and a console line.

use s1post_grpc_call::{ClosedBy, Hint, NEEDS_TLS, NO_METHOD, NO_REFLECTION, NOT_TLS, Outcome};
use s1post_runner::{ItemOutcome, ItemReport, Redactor, call::Answer};
use serde_json::{Value, json};

use super::GrpcCompose;
use crate::{
    ctx::Ctx,
    domain::{
        console::{ConsoleBody, Level},
        request::report::{Pair, ResponseView, SendReport},
        response::{StoredResponse, kind::ContentKind},
    },
};

/// Puts the result into the report and stores the body so the response pane reads it like an HTTP
/// one.
pub(super) fn answered(ctx: &Ctx, report: &mut SendReport, answer: &Answer, vaulted: &Redactor) {
    let view = vaulted.known_value(answer.view.clone());
    let view: Outcome = serde_json::from_value(view).unwrap_or_default();
    let text = String::from_utf8_lossy(&answer.body);
    let body: bytes::Bytes = vaulted.known(&text).into_owned().into();
    let pairs = |list: &[(String, String)]| {
        list.iter()
            .map(|(name, value)| Pair {
                name: name.clone(),
                value: value.clone(),
                secret: false,
            })
            .collect()
    };
    report.response = Some(ResponseView {
        status: 200,
        reason: "OK".into(),
        version: "HTTP/2".into(),
        headers: pairs(&view.metadata),
        trailers: pairs(&view.trailers),
        mime: "application/json".into(),
        language: ContentKind::Json,
        size: body.len() as u64,
        ..ResponseView::default()
    });
    report.grpc = Some(view);
    ctx.app.responses().put(
        &report.id,
        StoredResponse {
            mime: "application/json".into(),
            kind: ContentKind::Json,
            body,
            arrivals: [].into(),
        },
    );
}

/// One console line for the call, masked like everything in the console.
pub(super) fn note(
    ctx: &Ctx,
    send: &str,
    item: &ItemReport,
    compose: &GrpcCompose,
    report: &SendReport,
    redactor: &Redactor,
    vaulted: &Redactor,
) {
    let (Some(view), ItemOutcome::Called(answer)) = (&report.grpc, &item.outcome) else {
        return;
    };
    let pairs = |list: &[(String, String)]| {
        let entries = list.iter();
        let entries = entries.map(|(name, value)| (name.clone(), Value::from(value.clone())));
        Value::Object(entries.collect())
    };
    let sent: Vec<(String, String)> = answer
        .sent
        .iter()
        .map(|header| (header.name.clone(), header.value.clone()))
        .collect();
    let title = format!(
        "gRPC {} {} → {} {}",
        compose.doc.method, answer.url, view.code, view.name
    );
    let detail = json!({
        "sent": view.sent,
        "received": view.received,
        "requestMetadata": pairs(&sent),
        "responseMetadata": pairs(&view.metadata),
        "trailers": pairs(&view.trailers),
    });
    let values = [Value::from(title), detail];
    let masked: Vec<Value> = values
        .iter()
        .cloned()
        .map(|value| redactor.value(value))
        .collect();
    let values: Vec<Value> = values
        .into_iter()
        .map(|value| vaulted.known_value(value))
        .collect();
    let body = ConsoleBody::Log {
        level: Level::Info,
        masked: (masked != values).then_some(masked),
        values,
    };
    ctx.app.console().write(ctx, send, Some(&item.item), body);
}

/// Errors the app can guess a fix for.
pub(super) fn hinted(report: &SendReport) -> Option<Outcome> {
    let message = &report.error.as_ref()?.message;
    let hint = if message == NOT_TLS {
        Hint::UsePlain
    } else if message == NEEDS_TLS {
        Hint::UseTls
    } else if message == NO_REFLECTION || message.starts_with(NO_METHOD) {
        Hint::Definition
    } else {
        let (_, names) =
            message.split_once("host name mismatch: the certificate is issued for ")?;
        let (names, _) = names.split_once(", not ")?;
        // A name like `*.host` cannot be filled in for checking.
        let mut names = names.split(", ").filter(|name| !name.contains(['*', '…']));
        Hint::ServerName(names.next()?.to_owned())
    };
    Some(suggesting(hint))
}

pub(super) fn suggesting(hint: Hint) -> Outcome {
    Outcome {
        hint: Some(hint),
        closed_by: ClosedBy::Network,
        ..Outcome::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::request::Failure;

    fn suggested(names: &str) -> Option<Hint> {
        let message =
            format!("host name mismatch: the certificate is issued for {names}, not 10.0.0.1");
        let report = SendReport {
            error: Some(Failure::not_sent(&message)),
            ..SendReport::default()
        };
        hinted(&report).and_then(|outcome| outcome.hint)
    }

    #[test]
    fn only_a_concrete_name_of_the_certificate_is_offered() {
        let name = |name: &str| Some(Hint::ServerName(name.to_owned()));
        assert_eq!(suggested("shop.test, api.shop.test"), name("shop.test"));
        assert_eq!(suggested("*.shop.test, shop.test, …"), name("shop.test"));
        assert_eq!(suggested("*.shop.test"), None);
    }
}
