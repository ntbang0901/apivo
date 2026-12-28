use super::{super::*, initializer, is_plain, joined, program};
use crate::snippet::{
    form,
    option::{FOLLOW, FRAME, INDENT_4, SPACES, TIMEOUT, TRIM},
    quote::{csharp_text, java as text},
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "csharp-restsharp",
    language: "C#",
    library: "RestSharp",
    highlight: "csharp",
    options: &[FRAME, SPACES, INDENT_4, FOLLOW, TIMEOUT, TRIM],
    logins: &["basic"],
    lacks: &[Gap::HeaderLetters, Gap::Http2, Gap::Method],
    types_forms: false,
    joins_headers: true,
    write,
};

fn write(request: &SnippetRequest, chosen: &Chosen, code: &mut Code) {
    let usings = [
        ("System", ""),
        ("System.IO", "File."),
        ("System.IO", "MemoryStream("),
        ("System.Text", "Encoding."),
        ("System.Threading.Tasks", ""),
        ("RestSharp", ""),
        ("RestSharp.Authenticators", "HttpBasicAuthenticator("),
    ];
    program(code, chosen.toggle("frame"), &usings, |code| {
        client(request, code);
        code.blank();
        code.line(format!(
            "var request = new RestRequest(\"\", Method.{});",
            method(&request.method)
        ));
        let is_typed = matches!(
            request.body,
            SnippetBody::Text(_) | SnippetBody::File(_) | SnippetBody::Form(_)
        );
        for (name, value) in &request.headers {
            // The content type travels with the body.
            if is_typed && name.eq_ignore_ascii_case("content-type") {
                continue;
            }
            code.line(format!(
                "request.AddHeader({}, {});",
                text(name),
                text(value)
            ));
        }
        body(request, code);
        code.blank();
        code.line("var response = await client.ExecuteAsync(request);");
        code.line("Console.WriteLine(response.Content);");
    });
}

/// Names in RestSharp's `Method` enum.
fn method(method: &str) -> String {
    let mut chars = method.chars();
    let first = chars.next().map(|c| c.to_ascii_uppercase());
    first
        .into_iter()
        .chain(chars.map(|c| c.to_ascii_lowercase()))
        .collect()
}

fn client(request: &SnippetRequest, code: &mut Code) {
    let mut rows = vec![];
    if !request.follow_redirects {
        rows.push("FollowRedirects = false".to_owned());
    }
    if request.timeout_ms > 0 {
        let millis = request.timeout_ms;
        rows.push(format!("Timeout = TimeSpan.FromMilliseconds({millis})"));
    }
    if !request.verify_tls {
        rows.push(
            "RemoteCertificateValidationCallback = (sender, certificate, chain, errors) => true"
                .to_owned(),
        );
    }
    if let Some(login) = &request.login {
        let (user, password) = (text(&login.user()), text(login.password()));
        rows.push(format!(
            "Authenticator = new HttpBasicAuthenticator({user}, {password})"
        ));
    }
    let url = text(&request.url);
    let end = if rows.is_empty() { ";" } else { "" };
    code.line(format!("var options = new RestClientOptions({url}){end}"));
    initializer(&rows, code);
    code.line("using var client = new RestClient(options);");
}

fn body(request: &SnippetRequest, code: &mut Code) {
    let kind = request.header("content-type");
    // `AddStringBody` fails when the content type has parameters such as `charset`.
    let is_short = kind.is_none_or(|kind| !kind.contains(';'));
    let kind = kind.map_or_else(|| "null".to_owned(), text);
    let mut add = |body: String| {
        code.line(if is_short {
            format!("request.AddStringBody({body}, {kind});")
        } else {
            format!("request.AddBody(Encoding.UTF8.GetBytes({body}), {kind});")
        });
    };
    match &request.body {
        SnippetBody::None => {}
        SnippetBody::Text(body) => add(csharp_text(body)),
        SnippetBody::Form(fields) => add(text(&form::encoded(fields))),
        SnippetBody::File(path) => {
            code.line(format!(
                "request.AddBody(File.ReadAllBytes({}), {kind});",
                text(path)
            ));
        }
        SnippetBody::Multipart(parts) if !parts.iter().all(is_simple) => {
            let kind = text(&joined(parts, code));
            code.line(format!("request.AddBody(form.ToArray(), {kind});"));
        }
        SnippetBody::Multipart(parts) => {
            code.line("request.AlwaysMultipartFormData = true;");
            for part in parts {
                code.line(multipart(part));
            }
        }
    }
}

/// `AddParameter` takes no content type for a text field.
fn is_simple(part: &SnippetPart) -> bool {
    is_plain(part) && (part.is_file() || part.content_type.is_none())
}

fn multipart(part: &SnippetPart) -> String {
    let name = text(&part.name);
    match &part.content {
        PartContent::Text(value) => format!("request.AddParameter({name}, {});", text(value)),
        PartContent::File {
            path, name: file, ..
        } => format!(
            "request.AddFile({name}, File.ReadAllBytes({}), {}, {});",
            text(path),
            text(file),
            text(part.content_type.as_deref().unwrap_or_default())
        ),
    }
}
