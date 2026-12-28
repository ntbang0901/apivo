use super::{super::*, headers, imports, text};
use crate::snippet::{
    form,
    option::{FOLLOW, INDENT_2, SPACES, TIMEOUT, TRIM},
    quote::by_line,
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "dart-http",
    language: "Dart",
    library: "http",
    highlight: "dart",
    options: &[SPACES, INDENT_2, FOLLOW, TIMEOUT, TRIM],
    logins: &["basic"],
    lacks: &[Gap::HeaderLetters, Gap::Http2],
    types_forms: false,
    joins_headers: true,
    write,
};

fn write(request: &SnippetRequest, _: &Chosen, code: &mut Code) {
    let mut names = vec![];
    let needs_utf8 = matches!(request.body, SnippetBody::Text(_) | SnippetBody::Form(_));
    if needs_utf8 || request.login.is_some() {
        names.push("'dart:convert'");
    }
    if matches!(request.body, SnippetBody::File(_)) || !request.verify_tls {
        names.push("'dart:io'");
    }
    names.push("'package:http/http.dart' as http");
    if !request.verify_tls {
        names.push("'package:http/io_client.dart'");
    }
    if request
        .parts()
        .iter()
        .any(|part| part.content_type.is_some())
    {
        names.push("'package:http_parser/http_parser.dart'");
    }
    imports(&names, code);
    code.block("Future<void> main() async {", "}", |code| {
        let kind = match request.body {
            SnippetBody::Multipart(_) => "MultipartRequest",
            _ => "Request",
        };
        let (method, url) = (text(&request.method), text(&request.url));
        code.line(format!(
            "final request = http.{kind}({method}, Uri.parse({url}));"
        ));
        let headers = headers(request);
        if !headers.is_empty() {
            let headers = code.list("{", &headers, "}");
            code.line(format!("request.headers.addAll({headers});"));
        }
        body(request, code);
        if !request.follow_redirects {
            code.line("request.followRedirects = false;");
        }
        code.blank();
        send(request, code);
    });
}

fn send(request: &SnippetRequest, code: &mut Code) {
    if request.verify_tls {
        code.line("final client = http.Client();");
    } else {
        code.line(
            "final client = IOClient(HttpClient()..badCertificateCallback = (_, __, ___) => true);",
        );
    }
    let timeout = match request.timeout_ms {
        0 => String::new(),
        millis => format!(".timeout(const Duration(milliseconds: {millis}))"),
    };
    code.line(format!(
        "final response = await client.send(request){timeout};"
    ));
    code.line("print(await response.stream.bytesToString());");
    code.line("client.close();");
}

fn body(request: &SnippetRequest, code: &mut Code) {
    match &request.body {
        SnippetBody::None => {}
        // Assigning to body directly makes the library add a charset to Content-Type.
        SnippetBody::Text(body) => {
            let body = code.hang(&by_line(body, text), "");
            code.line(format!("request.bodyBytes = utf8.encode({body});"));
        }
        SnippetBody::Form(fields) => {
            let body = text(&form::encoded(fields));
            code.line(format!("request.bodyBytes = utf8.encode({body});"));
        }
        SnippetBody::File(path) => {
            code.line(format!(
                "request.bodyBytes = await File({}).readAsBytes();",
                text(path)
            ));
        }
        SnippetBody::Multipart(parts) => {
            for (index, one) in parts.iter().enumerate() {
                // fields is a map, so it keeps only one value per name.
                let is_new = parts[..index].iter().all(|before| before.name != one.name);
                part(one, is_new, code);
            }
        }
    }
}

fn part(part: &SnippetPart, is_new: bool, code: &mut Code) {
    let name = text(&part.name);
    let kind = part.content_type.as_deref();
    let kind = kind.map_or(String::new(), |kind| {
        format!(", contentType: MediaType.parse({})", text(kind))
    });
    code.line(match &part.content {
        PartContent::Text(value) if is_new && kind.is_empty() => {
            format!("request.fields[{name}] = {};", text(value))
        }
        PartContent::Text(value) => format!(
            "request.files.add(http.MultipartFile.fromString({name}, {}{kind}));",
            text(value)
        ),
        PartContent::File {
            path, name: file, ..
        } => format!(
            "request.files.add(await http.MultipartFile.fromPath({name}, {}, filename: {}{kind}));",
            text(path),
            text(file)
        ),
    });
}
