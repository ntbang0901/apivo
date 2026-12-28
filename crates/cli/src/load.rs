//! Reads the files named on the command line.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use s1post_cookies::Jar;
use s1post_core::{Body, Headers, Request, Scope, Variable};
use s1post_http::{CertSource, Client, ClientCert, ClientConfig, SendOptions};
use s1post_model::{
    Collection, Encoding, RowFormat, UrlDef, parse_dotenv, parse_rows, parse_scope,
};
use serde_json::Value;

use crate::workspace;

/// Reads a local file, or downloads when the path is a URL.
#[derive(Clone)]
pub struct Loader {
    client: ClientConfig,
    options: SendOptions,
}

impl Loader {
    /// Downloads with the same proxy, certificates and `--insecure` flag as the requests.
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
            None => std::fs::read(source).map_err(Into::into),
        };
        content.with_context(|| format!("cannot read {}", source.display()))
    }

    async fn download(&self, url: &str) -> Result<Vec<u8>> {
        let request = Request {
            method: "GET".to_owned(),
            url: UrlDef::parse(url).to_wire(Encoding::Standard)?,
            headers: Headers::from_iter([("Accept", "application/json, */*")]),
            body: Body::empty(),
        };
        let client = Client::new(self.client.clone())?;
        let exchange = client.send(request, &self.options).await?;
        let response = exchange.response();
        if response.status != 200 {
            bail!("the server replied with status {}", response.status);
        }
        Ok(response.body.to_vec())
    }

    pub async fn bytes(&self, source: &str) -> Result<Vec<u8>> {
        self.read(Path::new(source)).await
    }

    pub async fn collection(&self, source: &Path) -> Result<Collection> {
        let text = self.read(source).await?;
        if text.trim_ascii().is_empty() {
            bail!("{}: the file is empty", source.display());
        }
        Collection::parse(&text).with_context(|| source.display().to_string())
    }

    pub async fn scope(&self, source: &Path) -> Result<Scope> {
        if let Some(scope) = workspace::scope(source)? {
            return Ok(scope);
        }
        let text = self.read(source).await?;
        parse_scope(&text).with_context(|| source.display().to_string())
    }

    pub async fn rows(&self, source: &Path) -> Result<Vec<Scope>> {
        let text = self.read(source).await?;
        let rows = parse_rows(&text, RowFormat::guess(source, &text))
            .with_context(|| source.display().to_string())?;
        if rows.is_empty() {
            bail!("{}: the file has no data rows", source.display());
        }
        Ok(rows)
    }
}

fn is_url(text: &str) -> bool {
    text.starts_with("http://") || text.starts_with("https://")
}

/// Merges several environments. Variables in later files win, unless disabled.
pub fn merge(scopes: impl IntoIterator<Item = Scope>) -> Scope {
    let mut scopes = scopes.into_iter();
    let mut merged = scopes.next().unwrap_or_default();
    for mut next in scopes {
        let added = std::mem::replace(&mut next.values, merged.values);
        merged = next;
        for variable in added {
            if !variable.disabled {
                put(&mut merged, variable);
            } else if !merged.values.iter().any(|v| v.key == variable.key) {
                // Without it, --export-environment would lose it by overwriting the last file.
                merged.values.push(variable);
            }
        }
    }
    merged
}

/// Sets a variable, replacing one of the same name but keeping its description. A variable that is already
/// secret keeps its new value secret.
pub fn put(scope: &mut Scope, variable: Variable) {
    let place = |disabled_too: bool| {
        let same = |v: &Variable| v.key == variable.key && (disabled_too || !v.disabled);
        scope.values.iter().rposition(same)
    };
    // With duplicate names the request reads the last enabled one, so that one has to change.
    match place(false).or_else(|| place(true)) {
        Some(at) => {
            let known = &mut scope.values[at];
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

pub fn dotenv(path: &Path) -> Result<Vec<(String, String)>> {
    parse_dotenv(&text(path)?).with_context(|| path.display().to_string())
}

/// An empty file, such as one just made with `mktemp`, means no cookies yet.
pub fn jar(path: &Path) -> Result<Jar> {
    let text = text(path)?;
    if text.trim().is_empty() {
        return Ok(Jar::default());
    }
    Jar::from_json(&text).with_context(|| path.display().to_string())
}

pub fn text(path: &Path) -> Result<String> {
    std::fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))
}

/// List of client certificates, in Newman's file format.
pub fn client_certs(text: &str) -> Result<Vec<ClientCert>> {
    let list: Value = serde_json::from_str(text)?;
    let items = list.as_array().context("expected an array")?;
    let one = |(at, item): (usize, &Value)| -> Result<ClientCert> {
        let path = |key: &str| item[key]["src"].as_str().map(PathBuf::from);
        let missing = |what: &str| format!("item {} is missing {what}", at + 1);
        let source = match (path("cert"), path("pfx")) {
            (Some(cert), _) => CertSource::Pem {
                cert,
                key: path("key"),
            },
            (None, Some(pfx)) => CertSource::Pfx(pfx),
            (None, None) => bail!(missing("cert.src or pfx.src")),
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
    use crate::problem;

    fn file(name: &str, text: &str) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(name);
        std::fs::write(&path, text).unwrap();
        (dir, path)
    }

    fn message<T>(result: Result<T>) -> String {
        problem::explain(&result.err().unwrap())
    }

    #[tokio::test]
    async fn reads_a_file_or_a_url() {
        let (_dir, path) = file("a.txt", "xin chào");
        assert_eq!(loader().read(&path).await.unwrap(), "xin chào".as_bytes());

        let server = Server::start();
        server.reply("/c.json", Reply::text("from the network"));
        server.reply("/c.json", Reply::new(404));
        let url = PathBuf::from(server.url("/c.json"));
        assert_eq!(
            loader().read(&url).await.unwrap(),
            "from the network".as_bytes()
        );

        let refused = message(loader().read(&url).await);
        assert!(
            refused.ends_with("/c.json: the server replied with status 404"),
            "{refused}"
        );

        let missing = message(loader().read(Path::new("/nowhere/a.json")).await);
        assert_eq!(missing, "cannot read /nowhere/a.json: no such file");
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
            ..Variable::new("token", "off")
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
    fn a_disabled_variable_of_a_later_file_is_kept_disabled() {
        let mut later = scope("dev", &[]);
        let off = Variable {
            disabled: true,
            ..Variable::new("off", "kept")
        };
        later.values.push(off.clone());
        let merged = merge([scope("base", &[("a", "1")]), later]);
        assert_eq!(merged.values, [Variable::new("a", "1"), off]);
    }

    #[test]
    fn the_variable_a_request_reads_is_the_one_that_changes() {
        let mut twice = scope("dev", &[("v", "one"), ("v", "two")]);
        twice.values.push(Variable {
            disabled: true,
            ..Variable::new("v", "off")
        });
        put(&mut twice, Variable::new("v", "three"));
        assert_eq!(twice.get("v").unwrap(), "three");
        assert_eq!(twice.values[0].value, "one");
        assert_eq!(twice.values.len(), 3);
    }

    #[test]
    fn a_secret_stays_secret_when_its_value_changes() {
        let mut base = scope("base", &[]);
        base.values.push(Variable {
            kind: Some("secret".to_owned()),
            ..Variable::new("token", "old")
        });
        let merged = merge([base, scope("dev", &[("token", "new")])]);
        assert_eq!(merged.values[0].kind.as_deref(), Some("secret"));
        assert_eq!(merged.values[0].value, "new");
    }

    #[test]
    fn a_new_value_keeps_the_notes_of_the_old_variable() {
        let read = |values: Value| parse_scope(values.to_string().as_bytes()).unwrap();
        let mut merged = merge([
            read(
                json!({"color": "red", "values": [{"key": "a", "value": 1, "note": "old", "description": "about"}]}),
            ),
            read(
                json!({"description": "dev", "values": [{"key": "a", "value": 2, "note": "new"}]}),
            ),
        ]);
        put(&mut merged, Variable::new("a", 3));
        assert_eq!(
            serde_json::to_value(merged).unwrap(),
            json!({"description": "dev", "values": [{"key": "a", "value": 3, "note": "new", "description": "about"}]})
        );
    }

    #[test]
    fn reads_the_certificate_list_of_newman() {
        let list = json!([
            {
                "name": "one",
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
            ("{}", "expected an array"),
            (
                r#"[{"matches": []}]"#,
                "item 1 is missing cert.src or pfx.src",
            ),
            (r#"[{"cert": {"src": "x"}}]"#, "item 1 is missing matches"),
        ] {
            assert_eq!(message(client_certs(bad)), reason);
        }
    }

    fn loader() -> Loader {
        Loader::new(ClientConfig::default(), true)
    }
}
