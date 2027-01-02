//! Downloading a file from a web address, and telling which addresses are really Git repositories.

use std::{sync::Arc, time::Duration};

use apivo_core::{Body, Headers, Request};
use apivo_http::{Client, ClientConfig, Guard, SendOptions};
use apivo_model::{Encoding, UrlDef};
use url::Url;

const LIMIT: Duration = Duration::from_secs(60);
const MOST_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum Address {
    File {
        url: String,
        name: String,
        /// The file page of a private repository cannot be downloaded directly, so copy the
        /// repository then.
        repo: Option<Repo>,
    },
    Repo(Repo),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Repo {
    pub url: String,
    pub name: String,
    /// Empty means the default branch.
    pub branch: String,
    /// The folder inside the repository that the address points to.
    pub inside: String,
}

/// `None` when this text is not an address.
pub fn address(text: &str) -> Option<Address> {
    if text.contains(char::is_whitespace) {
        return None;
    }
    let is_scp = text.starts_with("git@") && text.contains(':');
    if is_scp || text.starts_with("ssh://") || text.starts_with("file://") {
        return Some(repo(text, "", ""));
    }
    let url = Url::parse(text).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = url.host_str()?.to_owned();
    let path = url.path().trim_matches('/').to_owned();
    let parts: Vec<&str> = path.split('/').collect();
    let at = |path: &str| {
        let mut url = url.clone();
        url.set_path(path);
        url.set_query(None);
        url.set_fragment(None);
        url.to_string()
    };
    if path.ends_with(".git") {
        return Some(repo(text, "", ""));
    }
    if let Some((project, rest)) = path.split_once("/-/") {
        if let Some(file) = rest.strip_prefix("blob/") {
            let raw = at(&format!("{project}/-/raw/{file}"));
            return Some(shown_file(raw, &at(project), file));
        }
        if let Some(tree) = rest.strip_prefix("tree/") {
            let (branch, inside) = tree.split_once('/').unwrap_or((tree, ""));
            return Some(folder(&at(project), branch, inside));
        }
    }
    if (host == "dev.azure.com" || host.ends_with(".visualstudio.com"))
        && let Some(found) = azure(&url, &parts, &at)
    {
        return Some(found);
    }
    match (host.as_str(), parts.as_slice()) {
        ("github.com" | "bitbucket.org", [owner, name]) => {
            Some(repo(&at(&format!("{owner}/{name}")), "", ""))
        }
        ("github.com", [owner, name, "blob" | "raw", rest @ ..]) => {
            let path = rest.join("/");
            let raw = format!("https://raw.githubusercontent.com/{owner}/{name}/{path}");
            Some(shown_file(raw, &at(&format!("{owner}/{name}")), &path))
        }
        ("github.com", [owner, name, "tree", branch, inside @ ..]) => Some(folder(
            &at(&format!("{owner}/{name}")),
            branch,
            &inside.join("/"),
        )),
        ("bitbucket.org", [owner, name, "src", rest @ ..]) => {
            let project = at(&format!("{owner}/{name}"));
            let path = rest.join("/");
            // A folder address ends with a slash.
            if url.path().ends_with('/') {
                let (branch, inside) = path.split_once('/').unwrap_or((&path, ""));
                return Some(folder(&project, branch, inside));
            }
            let raw = at(&format!("{owner}/{name}/raw/{path}"));
            Some(shown_file(raw, &project, &path))
        }
        ("bitbucket.org", [owner, name, "branch", branch @ ..]) => Some(folder(
            &at(&format!("{owner}/{name}")),
            &branch.join("/"),
            "",
        )),
        (host, [first, _, ..])
            if host.starts_with("gitlab.")
                && *first != "api"
                && url.query().is_none()
                && !parts
                    .iter()
                    .any(|part| matches!(*part, "-" | "raw" | "blob")) =>
        {
            Some(repo(&at(&path), "", ""))
        }
        _ => Some(file_at(text.to_owned())),
    }
}

/// A web address that does not read as a repository but may be one, so git is worth asking.
pub fn may_be_repo(text: &str) -> Option<Repo> {
    let url = Url::parse(text).ok()?;
    let is_web = matches!(url.scheme(), "http" | "https") && !text.contains(char::is_whitespace);
    let last = url.path().trim_end_matches('/').rsplit('/').next()?;
    // A query string and a file extension belong to a file, not to a repository.
    if !is_web || url.query().is_some() || last.is_empty() || last.contains('.') {
        return None;
    }
    repo_at(text)
}

/// Takes this address as the repository itself, when the user chose its branch or folder.
pub fn repo_at(url: &str) -> Option<Repo> {
    match repo(url, "", "") {
        Address::Repo(repo) => Some(repo),
        Address::File { .. } => None,
    }
}

/// The repository `link` points to, when the place returned a web page instead of a file. The host
/// name of a self-hosted server does not say whether it holds repositories; its pages, the sign-in
/// page included, do.
pub fn repo_behind(link: &str, page: &[u8]) -> Option<Repo> {
    let page = String::from_utf8_lossy(page).to_lowercase();
    let is_from = |names: &[&str]| names.iter().any(|name| page.contains(name));
    let is_gitea = is_from(&["gitea", "forgejo", "gogs"]);
    if !is_gitea && !is_from(&["gitlab", "gitbucket", "github"]) {
        return None;
    }
    let url = Url::parse(link).ok()?;
    let path = url.path().trim_matches('/');
    let path = path.split_once("/-/").map_or(path, |(project, _)| project);
    let parts: Vec<&str> = path.split('/').collect();
    let at = |path: &str| {
        let mut url = url.clone();
        url.set_path(path);
        url.set_query(None);
        url.set_fragment(None);
        url.to_string()
    };
    let found = match parts.as_slice() {
        [
            owner,
            name,
            "src" | "raw",
            "branch" | "tag",
            branch,
            inside @ ..,
        ] if is_gitea => folder(&at(&format!("{owner}/{name}")), branch, &inside.join("/")),
        [_, _, ..] => repo(&at(path), "", ""),
        _ => return None,
    };
    match found {
        Address::Repo(repo) => Some(repo),
        Address::File { .. } => None,
    }
}

/// `rest` is the `branch/path/to` part of a file page.
fn shown_file(raw: String, project: &str, rest: &str) -> Address {
    let (branch, inside) = rest.split_once('/').unwrap_or((rest, ""));
    let fallback = match folder(project, branch, inside) {
        Address::Repo(repo) => Some(repo),
        Address::File { .. } => None,
    };
    match file_at(raw) {
        Address::File { url, name, .. } => Address::File {
            url,
            name,
            repo: fallback,
        },
        other => other,
    }
}

/// Azure DevOps puts the branch and path after the `?`, and every file needs a sign-in, so the
/// repository is always copied.
fn azure(url: &Url, parts: &[&str], at: &impl Fn(&str) -> String) -> Option<Address> {
    let marker = parts.iter().position(|part| *part == "_git")?;
    let project = parts.get(..marker + 2)?.join("/");
    let query = |name: &str| {
        url.query_pairs()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    };
    // `version` is `GB<branch>` or `GT<tag>`.
    let version = query("version").unwrap_or_default();
    let branch = version
        .strip_prefix("GB")
        .or_else(|| version.strip_prefix("GT"))
        .unwrap_or_default();
    let inside = query("path").unwrap_or_default();
    Some(repo(&at(&project), branch, inside.trim_matches('/')))
}

fn decoded(text: &str) -> String {
    percent_encoding::percent_decode_str(text)
        .decode_utf8_lossy()
        .into_owned()
}

/// Branch and folder taken from the address bar, where accented letters and spaces arrive encoded.
fn folder(url: &str, branch: &str, inside: &str) -> Address {
    repo(url, &decoded(branch), &decoded(inside))
}

fn repo(url: &str, branch: &str, inside: &str) -> Address {
    let name = url
        .trim_end_matches('/')
        .rsplit(['/', ':'])
        .next()
        .unwrap_or_default();
    Address::Repo(Repo {
        url: url.to_owned(),
        name: name.trim_end_matches(".git").to_owned(),
        branch: branch.to_owned(),
        inside: inside.to_owned(),
    })
}

/// A name taken from the path, without the part after `?`, which often holds a token.
fn file_at(url: String) -> Address {
    let parsed = Url::parse(&url).ok();
    let last = parsed
        .as_ref()
        .and_then(|url| url.path_segments()?.rfind(|part| !part.is_empty()));
    let host = parsed
        .as_ref()
        .and_then(|url| url.host_str())
        .unwrap_or_default();
    let name = last.map(|name| {
        percent_encoding::percent_decode_str(name)
            .decode_utf8_lossy()
            .into_owned()
    });
    Address::File {
        name: name.unwrap_or_else(|| host.to_owned()),
        url,
        repo: None,
    }
}

/// Downloads many files over one connection. The message is for the user.
pub struct Downloader {
    client: Client,
    options: SendOptions,
}

impl Downloader {
    /// The outer error means the app is broken; the inner one means the user's network settings
    /// cannot be used yet.
    pub fn new(config: ClientConfig, verify_tls: bool) -> Result<Self, String> {
        let options = SendOptions {
            timeout: Some(LIMIT),
            max_body: Some(MOST_BYTES),
            verify_tls,
            ..SendOptions::default()
        };
        let client = Client::new(config).map_err(|error| error.to_string())?;
        Ok(Self { client, options })
    }

    /// Asks `guard` before every exchange, redirects included.
    #[must_use]
    pub fn guarded(mut self, guard: Option<Arc<dyn Guard>>) -> Self {
        self.options.guard = guard;
        self
    }

    /// The content, with the address it really lives at after following redirects.
    pub async fn get(&self, url: &str) -> Result<(Vec<u8>, String), String> {
        let url = UrlDef::parse(url).to_wire(Encoding::Standard);
        let mut headers = Headers::new();
        headers.push("Accept", "*/*");
        headers.push("User-Agent", "api-client");
        headers.push("Accept-Encoding", "gzip, deflate, br");
        let request = Request {
            method: "GET".into(),
            url: url.map_err(|error| error.to_string())?,
            headers,
            body: Body::empty(),
        };
        let exchange = self.client.send(request, &self.options).await;
        let exchange = exchange.map_err(|error| error.to_string())?;
        match exchange.response().status {
            200..=299 => Ok((
                exchange.response().body.to_vec(),
                exchange.last().request.url.to_string(),
            )),
            status @ (401 | 403 | 404) => Err(format!(
                "this address returned status {status}. If it needs a sign-in to view, download \
                    the file and then pick it"
            )),
            status => Err(format!("this address returned status {status}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(text: &str) -> (String, String) {
        match address(text) {
            Some(Address::File { url, name, .. }) => (url, name),
            other => panic!("{text}: {other:?}"),
        }
    }

    fn cloned(text: &str) -> (String, String, String) {
        match address(text) {
            Some(Address::Repo(repo)) => (repo.url, repo.branch, repo.inside),
            other => panic!("{text}: {other:?}"),
        }
    }

    #[test]
    fn pages_that_show_a_file_become_the_raw_file() {
        let raw = "https://raw.githubusercontent.com/a/b/main/x/đơn.json";
        assert_eq!(
            file("https://github.com/a/b/blob/main/x/đơn.json").0,
            raw.replace("đơn", "%C4%91%C6%A1n")
        );
        assert_eq!(
            file("https://github.com/a/b/blob/main/x/%C4%91%C6%A1n.json#L3").1,
            "đơn.json"
        );
        assert_eq!(
            file("https://git.company.test/n/a/b/-/blob/main/x.yaml?ref_type=heads").0,
            "https://git.company.test/n/a/b/-/raw/main/x.yaml"
        );
        assert_eq!(
            file("https://bitbucket.org/a/b/src/main/x.json").0,
            "https://bitbucket.org/a/b/raw/main/x.json"
        );
        assert_eq!(
            file("https://a.vn/tai?token=abc"),
            ("https://a.vn/tai?token=abc".into(), "tai".into())
        );
        assert_eq!(file("https://a.vn").1, "a.vn");
    }

    #[test]
    fn addresses_of_repositories_are_cloned() {
        let whole = |url: &str| (url.to_owned(), String::new(), String::new());
        assert_eq!(
            cloned("https://github.com/a/b"),
            whole("https://github.com/a/b")
        );
        assert_eq!(
            cloned("https://github.com/a/b/"),
            whole("https://github.com/a/b")
        );
        assert_eq!(
            cloned("https://git.company.test/n/a.git"),
            whole("https://git.company.test/n/a.git")
        );
        assert_eq!(
            cloned("git@github.com:a/b.git"),
            whole("git@github.com:a/b.git")
        );
        assert_eq!(
            cloned("https://gitlab.com/n/m/a"),
            whole("https://gitlab.com/n/m/a")
        );
        assert_eq!(
            cloned("https://gitlab.a.test:8443/n/m/a"),
            whole("https://gitlab.a.test:8443/n/m/a")
        );
        let part = (
            "https://github.com/a/b".to_owned(),
            "dev".to_owned(),
            "x/y".to_owned(),
        );
        assert_eq!(cloned("https://github.com/a/b/tree/dev/x/y"), part);
        let part = (
            "https://gitlab.com/n/a".to_owned(),
            "dev".to_owned(),
            "x".to_owned(),
        );
        assert_eq!(cloned("https://gitlab.com/n/a/-/tree/dev/x"), part);
        for text in [
            "https://github.com/a/b/tree/dev/Đơn hàng".replace(' ', "%20"),
            "https://gitlab.com/a/b/-/tree/dev/%C4%90%C6%A1n%20h%C3%A0ng".to_owned(),
            "https://bitbucket.org/a/b/src/dev/%C4%90%C6%A1n%20h%C3%A0ng/".to_owned(),
        ] {
            assert_eq!(cloned(&text).2, "Đơn hàng", "{text}");
        }
    }

    #[test]
    fn pages_of_private_files_remember_which_repository_to_clone() {
        let fallback = |text: &str| match address(text) {
            Some(Address::File { repo, .. }) => {
                let repo = repo.expect(text);
                (repo.url, repo.branch, repo.inside)
            }
            other => panic!("{text}: {other:?}"),
        };
        let part = |url: &str| (url.to_owned(), "main".to_owned(), "x/đơn.json".to_owned());
        assert_eq!(
            fallback("https://github.com/a/b/blob/main/x/%C4%91%C6%A1n.json"),
            part("https://github.com/a/b")
        );
        assert_eq!(
            fallback("https://gitlab.com/n/m/a/-/blob/main/x/đơn.json"),
            part("https://gitlab.com/n/m/a")
        );
        assert_eq!(
            fallback("https://bitbucket.org/a/b/src/main/x/đơn.json"),
            part("https://bitbucket.org/a/b")
        );
    }

    #[test]
    fn azure_and_bitbucket_folder_pages_are_cloned() {
        let part = |url: &str| {
            (
                url.to_owned(),
                "feature/new".to_owned(),
                "api/v1".to_owned(),
            )
        };
        assert_eq!(
            cloned("https://dev.azure.com/o/p/_git/r?path=/api/v1&version=GBfeature/new"),
            part("https://dev.azure.com/o/p/_git/r")
        );
        assert_eq!(
            cloned("https://o.visualstudio.com/p/_git/r?version=GBfeature%2Fnew&path=%2Fapi%2Fv1"),
            part("https://o.visualstudio.com/p/_git/r")
        );
        assert_eq!(
            cloned("https://dev.azure.com/o/p/_git/r").0,
            "https://dev.azure.com/o/p/_git/r"
        );
        assert_eq!(
            cloned("https://bitbucket.org/a/b/src/main/api/"),
            (
                "https://bitbucket.org/a/b".to_owned(),
                "main".to_owned(),
                "api".to_owned()
            )
        );
        assert_eq!(cloned("https://bitbucket.org/a/b/branch/dev").1, "dev");
    }

    #[test]
    fn files_on_a_self_hosted_gitlab_are_not_taken_for_repositories() {
        for link in [
            "https://gitlab.a.test/api/v4/projects/1/repository/files/a.json/raw",
            "https://gitlab.a.test/n/a/raw/main/a.json",
            "https://gitlab.a.test/n/a/-/raw/main/a.json",
            "https://gitlab.a.test/n/a?private_token=x",
        ] {
            assert_eq!(file(link).0, link);
        }
    }

    #[test]
    fn a_page_of_a_repository_host_leads_to_the_repository() {
        let behind = |link: &str, page: &str| {
            repo_behind(link, page.as_bytes()).map(|repo| (repo.url, repo.branch, repo.inside))
        };
        let part = |url: &str, branch: &str, inside: &str| {
            Some((url.to_owned(), branch.to_owned(), inside.to_owned()))
        };
        let gitlab = "<html><meta content=\"GitLab\" property=\"og:site_name\">";
        let gitea = "<html><meta name=\"author\" content=\"Forgejo\">";
        let project = part("https://code.a.test/n/m/a", "", "");
        assert_eq!(behind("https://code.a.test/n/m/a/", gitlab), project);
        assert_eq!(
            behind("https://code.a.test/n/m/a/-/issues?x=1#y", gitlab),
            project
        );
        assert_eq!(
            behind(
                "http://code.a.test:3000/n/a/src/branch/dev/api/%C4%91%C6%A1n.json",
                gitea
            ),
            part("http://code.a.test:3000/n/a", "dev", "api/đơn.json")
        );
        assert_eq!(behind("https://code.a.test/n", gitlab), None);
        assert_eq!(behind("https://code.a.test/n/a", "<html>Swagger UI"), None);
    }

    #[test]
    fn other_text_is_not_an_address() {
        for text in [
            "",
            "a.vn",
            "curl https://a.vn",
            "{}",
            "--upload-pack=x",
            "javascript:alert(1)",
        ] {
            assert_eq!(address(text), None, "{text}");
        }
    }
}
