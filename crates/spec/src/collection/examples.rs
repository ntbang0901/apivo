use s1post_store::{ExampleDoc, ExampleResponse, Field, id_from};

use super::{Builder, body::Sample, param, text::one_line};
use crate::{
    model::{Content, Operation, Response, is_json},
    schema::Side,
};

const MOST: usize = 30;

impl<'a> Builder<'_, 'a> {
    /// One sample per response, or one per named example.
    pub(super) fn examples(&mut self, operation: &Operation<'a>, id: &str) -> Vec<ExampleDoc> {
        let mut found: Vec<ExampleDoc> = vec![];
        let has_success = operation
            .responses
            .iter()
            .any(|one| one.status.starts_with('2'));
        for response in &operation.responses {
            let status = status(response.status, has_success);
            for (name, content, body) in self.contents_of(response) {
                let id = id_from(&format!("{id} example {} {}", response.status, found.len()));
                let mut headers: Vec<Field> = response
                    .headers
                    .iter()
                    .filter(|one| !one.name.eq_ignore_ascii_case("content-type"))
                    .map(|one| Field {
                        description: self.describe(one),
                        ..Field::new(one.name, param::spread(one, &self.header_value(one)))
                    })
                    .collect();
                if let Some(content) = content.filter(|one| !one.media.contains('*')) {
                    headers.insert(0, Field::new("Content-Type", content.media.trim()));
                }
                found.push(ExampleDoc {
                    id,
                    name: example_name(&name, response, status),
                    response: ExampleResponse {
                        status,
                        reason: reason(status).to_owned(),
                        headers,
                        body,
                        ..ExampleResponse::default()
                    },
                    ..ExampleDoc::default()
                });
            }
        }
        let dropped = found.len().saturating_sub(MOST);
        if dropped > 0 {
            found.truncate(MOST);
            let text = format!("Kept only the first {MOST} examples, {dropped} dropped");
            self.notes.add(id, text);
        }
        found
    }

    fn header_value(&self, header: &crate::model::Param<'a>) -> serde_json::Value {
        // Response headers only exist in samples, so sampling them like parameters is enough.
        self.param_value(header)
    }

    fn contents_of<'r>(
        &self,
        response: &'r Response<'a>,
    ) -> Vec<(String, Option<&'r Content<'a>>, String)> {
        let json = response.contents.iter().find(|one| is_json(&one.kind()));
        let Some(content) = json.or(response.contents.first()) else {
            return vec![(String::new(), None, String::new())];
        };
        if content.examples.is_empty() && self.is_binary(content) {
            return vec![(String::new(), Some(content), String::new())];
        }
        let mut samples = self.samples(content, Side::Response);
        // With the author's examples present, no generated sample is needed.
        if samples.len() > 1 && samples.len() > content.examples.len() {
            samples.remove(0);
        }
        let write = |(name, sample): (String, Sample)| {
            let body = self.write(content, &sample, Side::Response);
            (name, Some(content), body)
        };
        samples.into_iter().map(write).collect()
    }

    fn is_binary(&self, content: &Content<'a>) -> bool {
        let kind = content.kind();
        let is_text = is_json(&kind) || kind.starts_with("text/") || kind.contains("xml");
        !is_text
            && content
                .schema
                .is_none_or(|schema| self.schemas.is_file(schema))
    }
}

/// `2XX` is every status starting with 2. `default` is every status not listed, usually errors.
fn status(text: &str, has_success: bool) -> u16 {
    match text.to_ascii_uppercase().as_str() {
        "DEFAULT" if has_success => 0,
        "DEFAULT" => 200,
        text => text.replace('X', "0").parse().unwrap_or(0),
    }
}

fn example_name(name: &str, response: &Response, status: u16) -> String {
    let first = response
        .description
        .trim()
        .lines()
        .next()
        .unwrap_or_default();
    let names = [name, first, reason(status), response.status];
    let name = names.into_iter().find(|name| !name.trim().is_empty());
    one_line(name.unwrap_or_default(), 80)
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        202 => "Accepted",
        203 => "Non-Authoritative Information",
        204 => "No Content",
        205 => "Reset Content",
        206 => "Partial Content",
        207 => "Multi-Status",
        301 => "Moved Permanently",
        302 => "Found",
        303 => "See Other",
        304 => "Not Modified",
        307 => "Temporary Redirect",
        308 => "Permanent Redirect",
        400 => "Bad Request",
        401 => "Unauthorized",
        402 => "Payment Required",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        406 => "Not Acceptable",
        408 => "Request Timeout",
        409 => "Conflict",
        410 => "Gone",
        411 => "Length Required",
        412 => "Precondition Failed",
        413 => "Content Too Large",
        414 => "URI Too Long",
        415 => "Unsupported Media Type",
        416 => "Range Not Satisfiable",
        422 => "Unprocessable Content",
        423 => "Locked",
        424 => "Failed Dependency",
        428 => "Precondition Required",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        451 => "Unavailable For Legal Reasons",
        500 => "Internal Server Error",
        501 => "Not Implemented",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        504 => "Gateway Timeout",
        507 => "Insufficient Storage",
        _ => "",
    }
}
