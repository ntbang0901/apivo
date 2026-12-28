//! The web page of the repository host, worked out from the remote address.

use url::Url;

/// The page that opens a merge request for `branch`. `None` when the kind of host is unknown.
pub fn request_page(remote: &str, branch: &str) -> Option<String> {
    let place = Place::of(remote)?;
    let path = place.path.as_str();
    let words: Vec<&str> = path.split('/').collect();
    let start = match (place.host.as_str(), words.as_slice()) {
        ("github.com", [_, _]) => {
            let branch = encoded(branch);
            return Some(format!(
                "https://github.com/{path}/compare/{branch}?expand=1"
            ));
        }
        ("bitbucket.org", [_, _]) => {
            format!("https://bitbucket.org/{path}/pull-requests/new?source=")
        }
        ("dev.azure.com", [org, project, "_git", repo])
        | ("ssh.dev.azure.com", ["v3", org, project, repo]) => format!(
            "https://dev.azure.com/{org}/{project}/_git/{repo}/pullrequestcreate?sourceRef="
        ),
        (host, [_, _, ..]) if host.contains("gitlab") => return gitlab_page(remote, branch),
        _ => return None,
    };
    Some(request_page_from(&start, branch))
}

/// Like [`request_page`], when the server is known to be GitLab although its name does not say so.
pub fn gitlab_page(remote: &str, branch: &str) -> Option<String> {
    let project = project_page(remote)?;
    Some(request_page_from(
        &format!("{project}/-/{GITLAB_NEW}"),
        branch,
    ))
}

/// The repository's home page on the server.
pub fn project_page(remote: &str) -> Option<String> {
    let place = Place::of(remote)?;
    let is_project = place.path.contains('/');
    is_project.then(|| format!("{}/{}", place.site, place.path))
}

const GITLAB_NEW: &str = "merge_requests/new?merge_request%5Bsource_branch%5D=";

/// The start of the merge request page, missing only the branch name, read from what the server prints on
/// pushing `branch`. A self-hosted server gets the host, port and folder right, which the remote address does not tell.
pub fn request_start(said: &str, branch: &str) -> Option<String> {
    said.lines()
        .filter_map(|line| line.trim().strip_prefix("remote:"))
        .flat_map(str::split_whitespace)
        .filter(|word| Url::parse(word).is_ok_and(|url| is_web(&url) && url.username().is_empty()))
        .find_map(|link| start_of(link, branch))
}

fn start_of(link: &str, branch: &str) -> Option<String> {
    let kinds = ["merge_requests", "pull", "compare"];
    if !kinds.iter().any(|kind| link.contains(kind)) {
        return None;
    }
    let forms = [encoded(branch), in_path(branch), branch.to_owned()];
    let is_whole = |start: &&str| start.ends_with(['=', '/', '.']) || start.ends_with("%2F");
    if let Some(start) = forms
        .iter()
        .filter_map(|form| link.strip_suffix(form.as_str()))
        .find(is_whole)
    {
        return Some(start.to_owned());
    }
    // When the branch already has a merge request, the server prints that request's page, e.g. `…/merge_requests/12`.
    let (home, number) = link.trim_end_matches('/').rsplit_once('/')?;
    if number.is_empty() || !number.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    if let Some(project) = home.strip_suffix("merge_requests") {
        return Some(format!("{project}{GITLAB_NEW}"));
    }
    let project = home.strip_suffix("pulls")?;
    Some(format!("{project}compare/"))
}

/// The page that opens a merge request, from the start read by [`request_start`].
pub fn request_page_from(start: &str, branch: &str) -> String {
    let is_query = start.contains('?');
    let branch = if is_query {
        encoded(branch)
    } else {
        in_path(branch)
    };
    format!("{start}{branch}")
}

fn encoded(branch: &str) -> String {
    url::form_urlencoded::byte_serialize(branch.as_bytes()).collect()
}

/// Slashes in a branch name are kept as they are in the path.
fn in_path(branch: &str) -> String {
    encoded(branch).replace("%2F", "/")
}

fn is_web(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
}

/// Host and path of a remote address, including the `git@host:path/to` form. No username.
struct Place {
    host: String,
    /// The start of the web page, with a port when the remote is a web address.
    site: String,
    path: String,
}

impl Place {
    fn of(remote: &str) -> Option<Self> {
        if let Ok(url) = Url::parse(remote)
            && let Some(host) = url.host_str()
        {
            let site = match url.port() {
                _ if !is_web(&url) => format!("https://{host}"),
                Some(port) => format!("{}://{host}:{port}", url.scheme()),
                None => format!("{}://{host}", url.scheme()),
            };
            return Some(Self::new(host, site, url.path()));
        }
        let (server, path) = remote.split_once(':')?;
        let host = server.rsplit('@').next()?;
        let is_host = host.contains('.') && !host.contains('/');
        is_host.then(|| Self::new(host, format!("https://{host}"), path))
    }

    fn new(host: &str, site: String, path: &str) -> Self {
        let path = path.trim_matches('/');
        Self {
            host: host.to_owned(),
            site,
            path: path.strip_suffix(".git").unwrap_or(path).to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_host_has_its_own_page() {
        let page = |remote| request_page(remote, "sửa/giá").unwrap();
        let branch = "s%E1%BB%ADa%2Fgi%C3%A1";
        assert_eq!(
            page("git@github.com:a/b.git"),
            format!("https://github.com/a/b/compare/{branch}?expand=1")
        );
        assert_eq!(
            page("https://an@github.com/a/b"),
            format!("https://github.com/a/b/compare/{branch}?expand=1")
        );
        assert!(
            page("ssh://git@gitlab.cong-ty.vn:2222/n/m/a.git")
                .starts_with("https://gitlab.cong-ty.vn/n/m/a/-/merge_requests/new?")
        );
        assert!(
            page("https://bitbucket.org/a/b.git")
                .starts_with("https://bitbucket.org/a/b/pull-requests/new?source=")
        );
        let azure =
            format!("https://dev.azure.com/o/p/_git/r/pullrequestcreate?sourceRef={branch}");
        assert_eq!(page("git@ssh.dev.azure.com:v3/o/p/r"), azure);
        assert_eq!(page("https://o@dev.azure.com/o/p/_git/r"), azure);
        assert_eq!(request_page("/tmp/kho.git", "a"), None);
        assert_eq!(request_page("git@may-rieng.vn:a/b", "a"), None);
    }

    #[test]
    fn a_server_on_its_own_port_keeps_it() {
        let start = "/n/a/-/merge_requests/new?merge_request%5Bsource_branch%5D=x";
        for (remote, site) in [
            (
                "https://gitlab.a.test:8443/n/a.git",
                "https://gitlab.a.test:8443",
            ),
            ("http://gitlab.a.test/n/a", "http://gitlab.a.test"),
            (
                "ssh://git@gitlab.a.test:2222/n/a.git",
                "https://gitlab.a.test",
            ),
        ] {
            assert_eq!(request_page(remote, "x"), Some(format!("{site}{start}")));
        }
        assert_eq!(
            gitlab_page("git@git.a.test:n/a.git", "x"),
            Some(format!("https://git.a.test{start}"))
        );
        assert_eq!(
            project_page("git@git.a.test:n/a.git"),
            Some("https://git.a.test/n/a".into())
        );
        assert_eq!(project_page("/tmp/kho.git"), None);
        assert_eq!(project_page("file:///tmp/kho.git"), None);
    }

    #[test]
    fn what_a_server_says_after_a_push_tells_where_requests_are_opened() {
        let opened = |link: &str| {
            let said = format!(
                "remote: \nremote: To create a merge request for fix/a, visit:        \n\
                 remote:   {link}        \nremote: \nTo git.a.test:n/a.git\n"
            );
            request_start(&said, "fix/a").map(|start| request_page_from(&start, "b/c"))
        };
        let new = "merge_requests/new?merge_request%5Bsource_branch%5D=";
        for (link, page) in [
            (
                format!("https://a.test:81/lab/n/a/-/{new}fix%2Fa"),
                format!("https://a.test:81/lab/n/a/-/{new}b%2Fc"),
            ),
            (
                "https://a.test/n/a/-/merge_requests/12".into(),
                format!("https://a.test/n/a/-/{new}b%2Fc"),
            ),
            (
                "http://a.test/n/a/compare/main...fix/a".into(),
                "http://a.test/n/a/compare/main...b/c".into(),
            ),
            (
                "http://a.test/n/a/pulls/3".into(),
                "http://a.test/n/a/compare/b/c".into(),
            ),
            (
                "https://a.test/n/a/pull/new/fix/a".into(),
                "https://a.test/n/a/pull/new/b/c".into(),
            ),
            (
                "https://a.test/projects/N/repos/a/pull-requests?create&sourceBranch=refs%2Fheads%2Ffix%2Fa"
                    .into(),
                "https://a.test/projects/N/repos/a/pull-requests?create&sourceBranch=refs%2Fheads%2Fb%2Fc"
                    .into(),
            ),
        ] {
            assert_eq!(opened(&link), Some(page), "{link}");
        }
        for link in [
            "https://a.test/tin-tuc/fix/a",
            "https://a.test/n/a/compare/hot-fix/a",
            "https://a.test/n/a/pulls/moi",
            "https://an:mat-khau@a.test/n/a/compare/fix/a",
            "javascript:compare/fix/a",
        ] {
            assert_eq!(opened(link), None, "{link}");
        }
        // A branch name printed by this machine's git does not count.
        assert_eq!(
            request_start("https://a.test/n/a/compare/fix/a\n", "fix/a"),
            None
        );
    }
}
