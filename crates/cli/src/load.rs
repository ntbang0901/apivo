//! Đọc các file mà người dùng ghi trên dòng lệnh.

use std::{
    io,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, anyhow, bail};
use s1post_cookies::Jar;
use s1post_core::{Body, Headers, Request, Scope, Variable};
use s1post_http::{CertSource, Client, ClientCert, ClientConfig, SendOptions};
use s1post_model::{Collection, RowFormat, UrlDef, parse_dotenv, parse_rows, parse_scope};
use serde_json::Value;

/// Đọc file trên máy, hoặc tải về khi đường dẫn là URL.
pub struct Loader {
    client: ClientConfig,
    options: SendOptions,
}

impl Loader {
    /// Tải về bằng đúng proxy, chứng chỉ và cờ `--insecure` của các request.
    pub fn new(client: ClientConfig, verify_tls: bool) -> Self {
        let options = SendOptions {
            verify_tls,
            ..SendOptions::default()
        };
        Self { client, options }
    }

    async fn read(&self, source: &Path) -> Result<Vec<u8>> {
        let url = source.to_str().filter(|text| is_url(text));
        let content = match url {
            Some(url) => self.download(url).await,
            None => std::fs::read(source).map_err(|error| anyhow!(reason(&error))),
        };
        content.with_context(|| format!("không đọc được {}", source.display()))
    }

    async fn download(&self, url: &str) -> Result<Vec<u8>> {
        let request = Request {
            method: "GET".to_owned(),
            url: UrlDef::parse(url).to_wire(true)?,
            headers: Headers::from_iter([("Accept", "application/json, */*")]),
            body: Body::empty(),
        };
        let client = Client::new(self.client.clone())?;
        let exchange = client.send(request, &self.options).await?;
        let response = exchange.response();
        if response.status != 200 {
            bail!("server trả về mã {}", response.status);
        }
        Ok(response.body.to_vec())
    }

    pub async fn collection(&self, source: &Path) -> Result<Collection> {
        let text = self.read(source).await?;
        Collection::parse(&text).with_context(|| source.display().to_string())
    }

    pub async fn scope(&self, source: &Path) -> Result<Scope> {
        let text = self.read(source).await?;
        parse_scope(&text).with_context(|| source.display().to_string())
    }

    pub async fn rows(&self, source: &Path) -> Result<Vec<Scope>> {
        let text = self.read(source).await?;
        let rows = parse_rows(&text, row_format(source, &text))
            .with_context(|| source.display().to_string())?;
        if rows.is_empty() {
            bail!("{}: file không có dòng dữ liệu nào", source.display());
        }
        Ok(rows)
    }
}

fn is_url(text: &str) -> bool {
    text.starts_with("http://") || text.starts_with("https://")
}

fn reason(error: &io::Error) -> String {
    match error.kind() {
        io::ErrorKind::NotFound => "không có file này".to_owned(),
        io::ErrorKind::PermissionDenied => "không có quyền đọc".to_owned(),
        io::ErrorKind::IsADirectory => "đây là thư mục".to_owned(),
        _ => error.to_string(),
    }
}

/// Gộp nhiều environment. Biến ở file sau thắng, trừ khi nó đang bị tắt.
pub fn merge(scopes: impl IntoIterator<Item = Scope>) -> Scope {
    let mut scopes = scopes.into_iter();
    let mut merged = scopes.next().unwrap_or_default();
    for mut next in scopes {
        let added = std::mem::replace(&mut next.values, merged.values);
        merged = next;
        for variable in added.into_iter().filter(|v| !v.disabled) {
            put(&mut merged, variable);
        }
    }
    merged
}

/// Đặt biến, thay cho biến cùng tên nhưng giữ mô tả của nó. Biến đã là bí mật thì giá trị mới cũng là
/// bí mật.
pub fn put(scope: &mut Scope, variable: Variable) {
    match scope.values.iter_mut().find(|v| v.key == variable.key) {
        Some(known) => {
            if known.kind.as_deref() != Some("secret") {
                known.kind = variable.kind;
            }
            known.value = variable.value;
            known.disabled = variable.disabled;
            known.extra.extend(variable.extra);
        }
        None => scope.values.push(variable),
    }
}

fn row_format(path: &Path, text: &[u8]) -> RowFormat {
    let extension = path.extension().map(|e| e.to_ascii_lowercase());
    match extension.as_deref().and_then(|e| e.to_str()) {
        Some("csv") => RowFormat::Csv,
        Some("json") => RowFormat::Json,
        _ => {
            let text = String::from_utf8_lossy(text);
            let start = text.trim_start_matches('\u{feff}').trim_start();
            if start.starts_with(['[', '{']) {
                RowFormat::Json
            } else {
                RowFormat::Csv
            }
        }
    }
}

pub fn dotenv(path: &Path) -> Result<Vec<(String, String)>> {
    parse_dotenv(&text(path)?).with_context(|| path.display().to_string())
}

/// File rỗng, ví dụ vừa tạo bằng `mktemp`, là chưa có cookie nào.
pub fn jar(path: &Path) -> Result<Jar> {
    let text = text(path)?;
    if text.trim().is_empty() {
        return Ok(Jar::default());
    }
    Jar::from_json(&text).with_context(|| path.display().to_string())
}

pub fn text(path: &Path) -> Result<String> {
    std::fs::read_to_string(path)
        .map_err(|error| anyhow!("không đọc được {}: {}", path.display(), reason(&error)))
}

/// Danh sách chứng chỉ client, cùng dạng với file của Newman.
pub fn client_certs(text: &str) -> Result<Vec<ClientCert>> {
    let list: Value = serde_json::from_str(text)?;
    let items = list.as_array().context("cần một mảng")?;
    let one = |(at, item): (usize, &Value)| -> Result<ClientCert> {
        let path = |key: &str| item[key]["src"].as_str().map(PathBuf::from);
        let missing = |what: &str| format!("mục thứ {} thiếu {what}", at + 1);
        let source = match (path("cert"), path("pfx")) {
            (Some(cert), _) => CertSource::Pem {
                cert,
                key: path("key"),
            },
            (None, Some(pfx)) => CertSource::Pfx(pfx),
            (None, None) => bail!(missing("cert.src hoặc pfx.src")),
        };
        let matches = item["matches"].as_array();
        Ok(ClientCert {
            matches: matches
                .with_context(|| missing("matches"))?
                .iter()
                .filter_map(|pattern| pattern.as_str().map(str::to_owned))
                .collect(),
            source,
            passphrase: item["passphrase"].as_str().map(str::to_owned),
        })
    };
    items.iter().enumerate().map(one).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use s1post_testkit::{Reply, Server};

    use super::*;

    fn file(name: &str, text: &str) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(name);
        std::fs::write(&path, text).unwrap();
        (dir, path)
    }

    fn message<T>(result: Result<T>) -> String {
        format!("{:#}", result.err().unwrap())
    }

    #[tokio::test]
    async fn reads_a_file_or_a_url() {
        let (_dir, path) = file("a.txt", "xin chào");
        assert_eq!(loader().read(&path).await.unwrap(), "xin chào".as_bytes());

        let server = Server::start();
        server.reply("/c.json", Reply::text("từ mạng"));
        server.reply("/c.json", Reply::new(404));
        let url = PathBuf::from(server.url("/c.json"));
        assert_eq!(loader().read(&url).await.unwrap(), "từ mạng".as_bytes());

        let refused = message(loader().read(&url).await);
        assert!(
            refused.ends_with("/c.json: server trả về mã 404"),
            "{refused}"
        );

        let missing = message(loader().read(Path::new("/không/có.json")).await);
        assert_eq!(missing, "không đọc được /không/có.json: không có file này");
    }

    #[test]
    fn row_format_follows_the_extension_then_the_content() {
        for (name, text, format) in [
            ("a.csv", "[1]", RowFormat::Csv),
            ("a.JSON", "a,b", RowFormat::Json),
            ("a", "\u{feff} [{}]", RowFormat::Json),
            ("a.txt", "a,b\n1,2", RowFormat::Csv),
        ] {
            assert_eq!(
                row_format(Path::new(name), text.as_bytes()),
                format,
                "{name}"
            );
        }
    }

    fn scope(name: &str, values: &[(&str, &str)]) -> Scope {
        Scope {
            name: Some(name.to_owned()),
            ..values.iter().copied().collect()
        }
    }

    #[test]
    fn a_later_environment_wins() {
        let mut later = scope("dev", &[("host", "b"), ("port", "1")]);
        later.values.push(Variable {
            disabled: true,
            ..Variable::new("token", "tắt")
        });
        let merged = merge([scope("base", &[("host", "a"), ("token", "t")]), later]);
        assert_eq!(merged.name.as_deref(), Some("dev"));
        assert_eq!(
            merged.values,
            [
                Variable::new("host", "b"),
                Variable::new("token", "t"),
                Variable::new("port", "1"),
            ]
        );
        assert_eq!(merge([]), Scope::default());
    }

    #[test]
    fn a_secret_stays_secret_when_its_value_changes() {
        let mut base = scope("base", &[]);
        base.values.push(Variable {
            kind: Some("secret".to_owned()),
            ..Variable::new("token", "cũ")
        });
        let merged = merge([base, scope("dev", &[("token", "mới")])]);
        assert_eq!(merged.values[0].kind.as_deref(), Some("secret"));
        assert_eq!(merged.values[0].value, "mới");
    }

    #[test]
    fn a_new_value_keeps_the_notes_of_the_old_variable() {
        let read = |values: Value| parse_scope(values.to_string().as_bytes()).unwrap();
        let mut merged = merge([
            read(
                json!({"color": "red", "values": [{"key": "a", "value": 1, "note": "cũ", "description": "mô tả"}]}),
            ),
            read(
                json!({"description": "dev", "values": [{"key": "a", "value": 2, "note": "mới"}]}),
            ),
        ]);
        put(&mut merged, Variable::new("a", 3));
        assert_eq!(
            serde_json::to_value(merged).unwrap(),
            json!({"description": "dev", "values": [{"key": "a", "value": 3, "note": "mới", "description": "mô tả"}]})
        );
    }

    #[test]
    fn reads_the_certificate_list_of_newman() {
        let list = json!([
            {
                "name": "một",
                "matches": ["https://a.test/*"],
                "key": {"src": "a.key"},
                "cert": {"src": "a.crt"},
                "passphrase": "mật"
            },
            {"matches": ["https://b.test/*"], "pfx": {"src": "b.pfx"}}
        ]);
        let certs = client_certs(&list.to_string()).unwrap();
        assert_eq!(certs[0].matches, ["https://a.test/*"]);
        assert_eq!(certs[0].passphrase.as_deref(), Some("mật"));
        assert!(
            matches!(&certs[0].source, CertSource::Pem { cert, key: Some(key) }
                if cert == Path::new("a.crt") && key == Path::new("a.key"))
        );
        assert!(matches!(&certs[1].source, CertSource::Pfx(path) if path == Path::new("b.pfx")));

        for (bad, reason) in [
            ("{}", "cần một mảng"),
            (
                r#"[{"matches": []}]"#,
                "mục thứ 1 thiếu cert.src hoặc pfx.src",
            ),
            (r#"[{"cert": {"src": "x"}}]"#, "mục thứ 1 thiếu matches"),
        ] {
            assert_eq!(message(client_certs(bad)), reason);
        }
    }

    fn loader() -> Loader {
        Loader::new(ClientConfig::default(), true)
    }
}
