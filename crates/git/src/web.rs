//! Địa chỉ trang web của nơi chứa repo, tính từ địa chỉ remote.

use url::Url;

/// Trang mở yêu cầu gộp cho `branch`. `None` khi không biết nơi chứa repo là loại nào.
pub fn request_page(remote: &str, branch: &str) -> Option<String> {
    let (host, path) = parts(remote)?;
    let path = path.trim_matches('/').trim_end_matches(".git");
    let branch: String = url::form_urlencoded::byte_serialize(branch.as_bytes()).collect();
    let words: Vec<&str> = path.split('/').collect();
    let page = match (host.as_str(), words.as_slice()) {
        ("github.com", [_, _]) => format!("https://github.com/{path}/compare/{branch}?expand=1"),
        ("bitbucket.org", [_, _]) => {
            format!("https://bitbucket.org/{path}/pull-requests/new?source={branch}")
        }
        ("dev.azure.com", [org, project, "_git", repo])
        | ("ssh.dev.azure.com", ["v3", org, project, repo]) => format!(
            "https://dev.azure.com/{org}/{project}/_git/{repo}/pullrequestcreate?sourceRef={branch}"
        ),
        _ if host.contains("gitlab") && words.len() >= 2 => format!(
            "https://{host}/{path}/-/merge_requests/new?merge_request%5Bsource_branch%5D={branch}"
        ),
        _ => return None,
    };
    Some(page)
}

/// Máy và đường dẫn của một địa chỉ remote, kể cả dạng `git@máy:đường/dẫn`. Không kèm tên đăng nhập.
fn parts(remote: &str) -> Option<(String, String)> {
    if let Ok(url) = Url::parse(remote)
        && let Some(host) = url.host_str()
    {
        return Some((host.to_owned(), url.path().to_owned()));
    }
    let (server, path) = remote.split_once(':')?;
    let host = server.rsplit('@').next()?;
    (host.contains('.') && !host.contains('/')).then(|| (host.to_owned(), path.to_owned()))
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
}
