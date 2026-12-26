use super::{
    form::strict_url,
    option::{INDENT_2, SPACES, TIMEOUT, TRIM},
    quote::ruby as text,
    *,
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "ruby-net-http",
    language: "Ruby",
    library: "Net::HTTP",
    highlight: "ruby",
    options: &[SPACES, INDENT_2, TIMEOUT, TRIM],
    logins: &["basic"],
    lacks: &[Gap::Redirects, Gap::Http2, Gap::TextPartType],
    types_forms: true,
    joins_headers: false,
    write,
};

fn write(request: &SnippetRequest, _: &Chosen, code: &mut Code) {
    code.line("require 'net/http'");
    code.blank();
    code.line(format!("uri = URI({})", text(&strict_url(&request.url))));
    code.line("http = Net::HTTP.new(uri.host, uri.port)");
    if !request.url.starts_with("http://") {
        code.line("http.use_ssl = uri.scheme == 'https'");
    }
    if !request.verify_tls {
        code.line("http.verify_mode = OpenSSL::SSL::VERIFY_NONE");
    }
    if request.timeout_ms > 0 {
        let seconds = f64::from(request.timeout_ms) / 1000.0;
        code.line(format!("http.open_timeout = {seconds}"));
        code.line(format!("http.read_timeout = {seconds}"));
    }
    code.blank();
    code.line(format!("request = {}", message(request)));
    for (index, (name, value)) in request.headers.iter().enumerate() {
        let before = &request.headers[..index];
        let is_new = before
            .iter()
            .all(|(own, _)| !own.eq_ignore_ascii_case(name));
        let (name, value) = (text(name), text(value));
        code.line(if is_new {
            format!("request[{name}] = {value}")
        } else {
            format!("request.add_field({name}, {value})")
        });
    }
    if let Some(login) = &request.login {
        let (user, password) = (text(&login.user()), text(login.password()));
        code.line(format!("request.basic_auth({user}, {password})"));
    }
    body(request, code);
    code.blank();
    code.line("response = http.request(request)");
    code.line("puts response.body");
}

fn message(request: &SnippetRequest) -> String {
    if request.needs(Gap::Method) {
        // Hai giá trị true: request có thể mang body, response có thể có body.
        let method = text(&request.method);
        return format!("Net::HTTPGenericRequest.new({method}, true, true, uri)");
    }
    let mut name = request.method.to_ascii_lowercase();
    name[..1].make_ascii_uppercase();
    format!("Net::HTTP::{name}.new(uri)")
}

fn body(request: &SnippetRequest, code: &mut Code) {
    match &request.body {
        SnippetBody::None => {}
        SnippetBody::Text(body) => code.line(format!("request.body = {}", text(body))),
        SnippetBody::File(path) => {
            code.line(format!("request.body = File.binread({})", text(path)));
        }
        SnippetBody::Form(fields) => {
            let field =
                |(name, value): &(String, String)| format!("[{}, {}]", text(name), text(value));
            let fields: Vec<_> = fields.iter().map(field).collect();
            let fields = code.list("[", &fields, "]");
            code.line(format!("request.set_form_data({fields})"));
        }
        SnippetBody::Multipart(parts) => {
            let parts: Vec<_> = parts.iter().map(part).collect();
            let parts = code.list("[", &parts, "]");
            code.line(format!("request.set_form({parts}, 'multipart/form-data')"));
        }
    }
}

fn part(part: &SnippetPart) -> String {
    let name = text(&part.name);
    match &part.content {
        PartContent::Text(value) => format!("[{name}, {}]", text(value)),
        PartContent::File {
            path, name: file, ..
        } => {
            let kind = part.content_type.as_deref();
            let kind = kind.map_or(String::new(), |kind| {
                format!(", content_type: {}", text(kind))
            });
            format!(
                "[{name}, File.open({}, 'rb'), {{ filename: {}{kind} }}]",
                text(path),
                text(file)
            )
        }
    }
}
