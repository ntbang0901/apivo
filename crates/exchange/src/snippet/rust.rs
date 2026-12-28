use super::{
    option::{FOLLOW, INDENT_4, SPACES, TIMEOUT, TRIM},
    quote::rust as text,
    *,
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "rust-reqwest",
    language: "Rust",
    library: "reqwest",
    highlight: "rust",
    options: &[SPACES, INDENT_4, FOLLOW, TIMEOUT, TRIM],
    logins: &["basic"],
    lacks: &[Gap::HeaderLetters],
    types_forms: true,
    joins_headers: false,
    write,
};

fn write(request: &SnippetRequest, _: &Chosen, code: &mut Code) {
    code.line("#[tokio::main]");
    code.block(
        "async fn main() -> Result<(), Box<dyn std::error::Error>> {",
        "}",
        |code| {
            client(request, code);
            if let SnippetBody::Multipart(parts) = &request.body {
                form(parts, code);
            }
            code.line("let response = client");
            code.nest(|code| send(request, code));
            code.line("println!(\"{}\", response.text().await?);");
            code.line("Ok(())");
        },
    );
}

fn client(request: &SnippetRequest, code: &mut Code) {
    let mut steps = vec![];
    if !request.follow_redirects {
        steps.push(".redirect(reqwest::redirect::Policy::none())".to_owned());
    }
    if request.timeout_ms > 0 {
        let millis = request.timeout_ms;
        steps.push(format!(
            ".timeout(std::time::Duration::from_millis({millis}))"
        ));
    }
    if !request.verify_tls {
        steps.push(".danger_accept_invalid_certs(true)".to_owned());
    }
    if steps.is_empty() {
        code.line("let client = reqwest::Client::new();");
        return;
    }
    code.line("let client = reqwest::Client::builder()");
    code.nest(|code| {
        for step in steps {
            code.line(step);
        }
        code.line(".build()?;");
    });
}

fn send(request: &SnippetRequest, code: &mut Code) {
    let method = if request.needs(Gap::Method) {
        format!("reqwest::Method::from_bytes(b{:?})?", request.method)
    } else {
        format!("reqwest::Method::{}", request.method)
    };
    code.line(format!(".request({method}, {})", text(&request.url)));
    for (name, value) in &request.headers {
        code.line(format!(".header({}, {})", text(name), text(value)));
    }
    if let Some(login) = &request.login {
        let (user, password) = (text(&login.user()), text(login.password()));
        code.line(format!(".basic_auth({user}, Some({password}))"));
    }
    match &request.body {
        SnippetBody::None => {}
        SnippetBody::Text(body) => code.line(format!(".body({})", text(body))),
        SnippetBody::File(path) => code.line(format!(".body(std::fs::read({})?)", text(path))),
        SnippetBody::Form(fields) => {
            let field =
                |(name, value): &(String, String)| format!("({}, {})", text(name), text(value));
            let fields: Vec<_> = fields.iter().map(field).collect();
            let fields = code.list("[", &fields, "]");
            code.line(format!(".form(&{fields})"));
        }
        SnippetBody::Multipart(_) => code.line(".multipart(form)"),
    }
    code.line(".send()");
    code.line(".await?;");
}

fn form(parts: &[SnippetPart], code: &mut Code) {
    code.line("let form = reqwest::multipart::Form::new()");
    code.nest(|code| {
        // By default reqwest writes non-ASCII names as `name*=utf-8''…`, which many servers cannot read.
        if parts.iter().any(|part| !part.has_ascii_names()) {
            code.line(".percent_encode_noop()");
        }
        for (index, part) in parts.iter().enumerate() {
            let end = if index + 1 == parts.len() { ";" } else { "" };
            code.line(format!("{}{end}", self::part(part)));
        }
    });
}

fn part(part: &SnippetPart) -> String {
    let name = text(&part.name);
    let kind = part.content_type.as_deref();
    let kind = kind.map_or(String::new(), |kind| format!(".mime_str({})?", text(kind)));
    match &part.content {
        PartContent::Text(value) if kind.is_empty() => format!(".text({name}, {})", text(value)),
        PartContent::Text(value) => {
            format!(
                ".part({name}, reqwest::multipart::Part::text({}){kind})",
                text(value)
            )
        }
        PartContent::File {
            path, name: file, ..
        } => format!(
            ".part({name}, reqwest::multipart::Part::bytes(std::fs::read({})?).file_name({}){kind})",
            text(path),
            text(file)
        ),
    }
}
