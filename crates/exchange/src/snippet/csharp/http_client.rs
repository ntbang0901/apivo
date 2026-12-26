use super::{super::*, initializer, is_plain, joined, program};
use crate::snippet::{
    option::{FOLLOW, FRAME, INDENT_4, SPACES, TIMEOUT, TRIM},
    quote::{csharp_text, java as text},
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "csharp-httpclient",
    language: "C#",
    library: "HttpClient",
    highlight: "csharp",
    options: &[FRAME, SPACES, INDENT_4, FOLLOW, TIMEOUT, TRIM],
    logins: &["basic", "digest", "ntlm"],
    lacks: &[Gap::HeaderLetters],
    types_forms: true,
    joins_headers: false,
    write,
};

fn write(request: &SnippetRequest, chosen: &Chosen, code: &mut Code) {
    let usings = [
        ("System", ""),
        ("System.Collections.Generic", "KeyValuePair<"),
        ("System.IO", "File."),
        ("System.IO", "MemoryStream("),
        ("System.Net", "NetworkCredential("),
        ("System.Net", "HttpVersion."),
        ("System.Net.Http", ""),
        ("System.Net.Http.Headers", "HeaderValue"),
        ("System.Text", "Encoding."),
        ("System.Threading.Tasks", ""),
    ];
    program(code, chosen.toggle("frame"), &usings, |code| {
        client(request, code);
        code.blank();
        message(request, code);
        content(request, code);
        code.blank();
        code.line("using var response = await client.SendAsync(request);");
        code.line("Console.WriteLine(await response.Content.ReadAsStringAsync());");
    });
}

fn client(request: &SnippetRequest, code: &mut Code) {
    let mut rows = vec![];
    if !request.follow_redirects {
        rows.push("AllowAutoRedirect = false".to_owned());
    }
    if !request.verify_tls {
        rows.push("ServerCertificateCustomValidationCallback = HttpClientHandler.DangerousAcceptAnyServerCertificateValidator".to_owned());
    }
    if let Some(login) = request.login.as_ref().filter(|login| !login.is("basic")) {
        rows.push(format!(
            "Credentials = new NetworkCredential({}, {}, {})",
            text(login.get("username")),
            text(login.password()),
            text(login.get("domain"))
        ));
    }
    if rows.is_empty() {
        code.line("using var client = new HttpClient();");
    } else {
        code.line("var handler = new HttpClientHandler");
        initializer(&rows, code);
        code.line("using var client = new HttpClient(handler);");
    }
    if request.timeout_ms > 0 {
        let millis = request.timeout_ms;
        code.line(format!(
            "client.Timeout = TimeSpan.FromMilliseconds({millis});"
        ));
    }
}

fn message(request: &SnippetRequest, code: &mut Code) {
    let (method, url) = (text(&request.method), text(&request.url));
    code.line(format!(
        "using var request = new HttpRequestMessage(new HttpMethod({method}), {url});"
    ));
    if request.http2 {
        code.line("request.Version = HttpVersion.Version20;");
    }
    for (name, value) in &request.headers {
        if !belongs_to_content(name) {
            code.line(format!(
                "request.Headers.TryAddWithoutValidation({}, {});",
                text(name),
                text(value)
            ));
        }
    }
    if let Some(login) = request.login("basic") {
        code.line(format!(
            "request.Headers.Authorization = new AuthenticationHeaderValue(\"Basic\", Convert.ToBase64String(Encoding.UTF8.GetBytes({})));",
            text(&login.pair())
        ));
    }
}

/// .NET chỉ nhận những header này ở phần nội dung.
fn belongs_to_content(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.starts_with("content-") || ["allow", "expires", "last-modified"].contains(&name.as_str())
}

fn content(request: &SnippetRequest, code: &mut Code) {
    let own: Vec<_> = request
        .headers
        .iter()
        .filter(|(name, _)| belongs_to_content(name))
        .collect();
    let value = match &request.body {
        SnippetBody::None if own.is_empty() => return,
        SnippetBody::None => "new ByteArrayContent(Array.Empty<byte>())".to_owned(),
        SnippetBody::Text(body) => format!("new StringContent({})", csharp_text(body)),
        SnippetBody::File(path) => {
            format!("new ByteArrayContent(File.ReadAllBytes({}))", text(path))
        }
        SnippetBody::Form(fields) => {
            code.blank();
            code.line("var content = new FormUrlEncodedContent(new[]");
            code.block("{", "});", |code| {
                for (name, value) in fields {
                    let (name, value) = (text(name), text(value));
                    code.line(format!(
                        "new KeyValuePair<string, string>({name}, {value}),"
                    ));
                }
            });
            String::new()
        }
        SnippetBody::Multipart(parts) if !parts.iter().all(is_plain) => {
            let kind = joined(parts, code);
            code.line("var content = new ByteArrayContent(form.ToArray());");
            code.line(format!("content.Headers.ContentType = {};", media(&kind)));
            String::new()
        }
        SnippetBody::Multipart(parts) => {
            code.blank();
            code.line("var content = new MultipartFormDataContent();");
            for part in parts {
                code.line(format!("content.Add({});", multipart(part)));
            }
            String::new()
        }
    };
    if !value.is_empty() {
        code.blank();
        code.line(format!("var content = {value};"));
    }
    if matches!(request.body, SnippetBody::Text(_)) && request.header("content-type").is_none() {
        code.line("content.Headers.ContentType = null;");
    }
    for (name, value) in own {
        if name.eq_ignore_ascii_case("content-type") {
            code.line(format!("content.Headers.ContentType = {};", media(value)));
        } else {
            code.line(format!(
                "content.Headers.TryAddWithoutValidation({}, {});",
                text(name),
                text(value)
            ));
        }
    }
    code.line("request.Content = content;");
}

fn media(kind: &str) -> String {
    format!("MediaTypeHeaderValue.Parse({})", text(kind))
}

fn multipart(part: &SnippetPart) -> String {
    let kind = part.content_type.as_deref().map(media);
    let kind = kind.unwrap_or_else(|| "null".to_owned());
    let headers = format!("{{ Headers = {{ ContentType = {kind} }} }}");
    let name = text(&part.name);
    match &part.content {
        PartContent::Text(value) => {
            format!(
                "new StringContent({}) {headers}, {name}",
                csharp_text(value)
            )
        }
        PartContent::File {
            path, name: file, ..
        } => format!(
            "new ByteArrayContent(File.ReadAllBytes({})) {headers}, {name}, {}",
            text(path),
            text(file)
        ),
    }
}
