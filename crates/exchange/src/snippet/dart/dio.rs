use super::{super::*, headers, imports, text};
use crate::snippet::{
    form,
    option::{FOLLOW, INDENT_2, SPACES, TIMEOUT, TRIM},
    quote::by_line,
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "dart-dio",
    language: "Dart",
    library: "dio",
    highlight: "dart",
    options: &[SPACES, INDENT_2, FOLLOW, TIMEOUT, TRIM],
    logins: &["basic"],
    lacks: &[Gap::HeaderLetters, Gap::Http2, Gap::TextPartType],
    types_forms: false,
    joins_headers: true,
    write,
};

fn write(request: &SnippetRequest, _: &Chosen, code: &mut Code) {
    let mut names = vec![];
    if request.login.is_some() {
        names.push("'dart:convert'");
    }
    if matches!(request.body, SnippetBody::File(_)) || !request.verify_tls {
        names.push("'dart:io'");
    }
    names.push("'package:dio/dio.dart'");
    if !request.verify_tls {
        names.push("'package:dio/io.dart'");
    }
    imports(&names, code);
    code.block("Future<void> main() async {", "}", |code| {
        code.line("final dio = Dio();");
        if !request.verify_tls {
            code.line("dio.httpClientAdapter = IOHttpClientAdapter(");
            code.nest(|code| {
                code.line("createHttpClient: () => HttpClient()..badCertificateCallback = (_, __, ___) => true,");
            });
            code.line(");");
        }
        let data = data(request, code);
        let mut rows = vec![text(&request.url)];
        rows.extend(data.map(|data| format!("data: {data}")));
        code.nest(|code| {
            let options = options(request, code);
            rows.push(format!("options: Options({options})"));
        });
        let call = code.list("(", &rows, ")");
        code.line(format!("final response = await dio.request<String>{call};"));
        code.line("print(response.data);");
    });
}

fn options(request: &SnippetRequest, code: &mut Code) -> String {
    let mut rows = vec![format!("method: {}", text(&request.method))];
    code.nest(|code| {
        let headers = headers(request);
        if !headers.is_empty() {
            rows.push(format!("headers: {}", code.list("{", &headers, "}")));
        }
    });
    if !request.follow_redirects {
        rows.push("followRedirects: false".to_owned());
        // dio treats every status outside 2xx as an error, so a redirect response would throw.
        rows.push("validateStatus: (_) => true".to_owned());
    }
    if request.timeout_ms > 0 {
        let millis = request.timeout_ms;
        rows.push(format!(
            "receiveTimeout: const Duration(milliseconds: {millis})"
        ));
    }
    rows.push("responseType: ResponseType.plain".to_owned());
    code.list("", &rows, "")
}

/// Write the setup and return the body expression.
fn data(request: &SnippetRequest, code: &mut Code) -> Option<String> {
    let parts = match &request.body {
        SnippetBody::None => return None,
        SnippetBody::Text(body) => {
            let body = code.hang(&by_line(body, text), "");
            code.line(format!("final data = {body};"));
            return Some("data".to_owned());
        }
        SnippetBody::Form(fields) => return Some(text(&form::encoded(fields))),
        SnippetBody::File(path) => {
            return Some(format!("await File({}).readAsBytes()", text(path)));
        }
        SnippetBody::Multipart(parts) => parts,
    };
    code.line("final form = FormData();");
    for part in parts {
        let name = text(&part.name);
        code.line(match &part.content {
            PartContent::Text(value) => {
                format!("form.fields.add(MapEntry({name}, {}));", text(value))
            }
            PartContent::File {
                path, name: file, ..
            } => {
                let kind = part.content_type.as_deref();
                let kind = kind.map_or(String::new(), |kind| {
                    format!(", contentType: DioMediaType.parse({})", text(kind))
                });
                format!(
                    "form.files.add(MapEntry({name}, await MultipartFile.fromFile({}, filename: {}{kind})));",
                    text(path),
                    text(file)
                )
            }
        });
    }
    Some("form".to_owned())
}
