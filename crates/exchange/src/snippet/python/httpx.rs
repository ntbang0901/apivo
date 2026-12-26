use super::{super::*, encoded, file_rows, latin, seconds, text};
use crate::snippet::{
    form,
    option::{FOLLOW, INDENT_4, SPACES, TIMEOUT, TRIM},
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "python-httpx",
    language: "Python",
    library: "HTTPX",
    highlight: "python",
    options: &[SPACES, INDENT_4, FOLLOW, TIMEOUT, TRIM],
    logins: &["basic", "digest"],
    lacks: &[],
    types_forms: false,
    joins_headers: false,
    write,
};

fn write(request: &SnippetRequest, _: &Chosen, code: &mut Code) {
    code.line("import httpx");
    code.blank();
    let mut rows = vec![text(&request.method), text(&request.url)];
    code.nest(|code| {
        let pair = |(name, value): &(String, String)| format!("({}, {})", text(name), latin(value));
        let headers: Vec<_> = request.headers.iter().map(pair).collect();
        if !headers.is_empty() {
            rows.push(format!("headers={}", code.list("[", &headers, "]")));
        }
        rows.extend(body(request, code));
    });
    if let Some(login) = &request.login {
        let (user, password) = (text(&login.user()), text(login.password()));
        rows.push(match login.kind.as_str() {
            "digest" => format!("auth=httpx.DigestAuth({user}, {password})"),
            _ => format!("auth=({user}, {password})"),
        });
    }
    // Hai lựa chọn này của HTTPX mặc định khác các thư viện khác, nên luôn viết ra.
    let follow = if request.follow_redirects {
        "True"
    } else {
        "False"
    };
    let timeout = match request.timeout_ms {
        0 => "None".to_owned(),
        millis => seconds(millis).to_string(),
    };
    let mut session = vec![
        format!("follow_redirects={follow}"),
        format!("timeout={timeout}"),
    ];
    if !request.verify_tls {
        session.push("verify=False".to_owned());
    }
    if request.http2 {
        let session = session.join(", ");
        code.line(format!("client = httpx.Client(http2=True, {session})"));
        code.line(format!(
            "response = client.request{}",
            code.list("(", &rows, ")")
        ));
    } else {
        rows.extend(session);
        code.line(format!(
            "response = httpx.request{}",
            code.list("(", &rows, ")")
        ));
    }
    code.line("print(response.text)");
}

fn body(request: &SnippetRequest, code: &Code) -> Option<String> {
    Some(match &request.body {
        SnippetBody::None => return None,
        SnippetBody::Text(body) => format!("content={}", encoded(body, code)),
        SnippetBody::Form(fields) => {
            format!("content={}", encoded(&form::encoded(fields), code))
        }
        SnippetBody::File(path) => format!("content=open({}, 'rb').read()", text(path)),
        SnippetBody::Multipart(parts) => {
            format!("files={}", code.list("[", &file_rows(parts), "]"))
        }
    })
}
