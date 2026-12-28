use std::{
    io::Read,
    path::Path,
    process::Stdio,
    time::{Duration, Instant},
};

use s1post_git::{Git, Limit, RemoteRefs};

use super::{Stop, files::FileSet, web::Repo};

const LIMIT: Duration = Duration::from_secs(120);
/// Địa chỉ SSH là do app đoán. Máy chủ không mở cổng SSH thì đừng để người dùng đợi lâu.
const SSH_LIMIT: Duration = Duration::from_secs(15);
const PROBE_LIMIT: Duration = Duration::from_secs(10);
const LOOK_AGAIN: Duration = Duration::from_millis(50);

/// Chép commit mới nhất của một repo về thư mục tạm, bằng git và khóa đăng nhập sẵn có của người dùng.
/// Câu lỗi là cho người dùng.
pub fn fetch(repo: &Repo, stop: &Stop) -> Result<FileSet, String> {
    if repo.inside.split(['/', '\\']).any(|part| part == "..") {
        return Err("đường dẫn trong repo không hợp lệ".into());
    }
    let mut url = repo.url.clone();
    let mut branch = repo.branch.clone();
    // Đường dẫn bắt đầu bằng `/` sẽ trỏ ra ngoài thư mục vừa chép.
    let mut inside = repo.inside.trim_matches('/').to_owned();
    let mut cloned = clone(&url, &branch, stop);
    if let Err(Failure::NoAccess) = cloned
        && let Some(ssh) = ssh_form(&url)
        && ssh_refs(&ssh, stop).is_ok()
    {
        // Nhiều người chỉ cài khóa SSH, còn địa chỉ chép từ trình duyệt là https.
        url = ssh;
        cloned = clone(&url, &branch, stop).map_err(|_| Failure::NoAccess);
    }
    if let Err(Failure::NoBranch) = cloned
        && let Some((found, rest)) = split_again(&url, &branch, &inside)
    {
        (branch, inside) = (found, rest);
        cloned = clone(&url, &branch, stop);
    }
    let dir = cloned.map_err(|failure| failure.to_string())?;
    FileSet::clone_of(repo.name.clone(), dir, &inside, stop).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => format!("repo không có thư mục {inside}"),
        _ => format!("không chép được repo về máy: {error}"),
    })
}

/// Những nhánh của repo, để người dùng chọn trước khi chép.
pub fn branches(url: &str, stop: &Stop) -> Result<RemoteRefs, String> {
    let limit = Limit {
        timeout: LIMIT,
        stop: Some(&stop.flag),
    };
    Git::new(std::env::temp_dir())
        .remote_refs(url, limit)
        .or_else(|error| match ssh_form(url) {
            Some(ssh) => ssh_refs(&ssh, stop).map_err(|_| error),
            None => Err(error),
        })
        .map_err(|error| error.to_string())
}

/// Quickly asks the given address whether it is a repository. SSH is not tried: most addresses asked
/// about are files, and a server with no SSH port makes it wait very long.
pub fn probe(url: &str, stop: &Stop) -> Option<RemoteRefs> {
    let limit = Limit {
        timeout: PROBE_LIMIT,
        stop: Some(&stop.flag),
    };
    let found = Git::new(std::env::temp_dir())
        .remote_refs(url, limit)
        .ok()?;
    // git also takes a page that answers anything for an empty repository, which offers no choice.
    (!found.branches.is_empty()).then_some(found)
}

fn ssh_refs(url: &str, stop: &Stop) -> Result<RemoteRefs, s1post_git::Error> {
    let limit = Limit {
        timeout: SSH_LIMIT,
        stop: Some(&stop.flag),
    };
    Git::new(std::env::temp_dir()).remote_refs(url, limit)
}

/// Địa chỉ `…/tree/a/b/c` không cho biết tên nhánh dài tới đâu khi nhánh có dấu gạch chéo.
fn split_again(url: &str, branch: &str, inside: &str) -> Option<(String, String)> {
    let whole = format!("{branch}/{inside}");
    let known = branches(url, &Stop::default()).ok()?;
    known.branches.into_iter().find_map(|name| {
        let rest = whole.strip_prefix(&name)?;
        let rest = rest.strip_prefix('/').or(rest.is_empty().then_some(""))?;
        (name != branch).then(|| (name, rest.trim_matches('/').to_owned()))
    })
}

fn ssh_form(url: &str) -> Option<String> {
    let parsed = url::Url::parse(url).ok()?;
    if parsed.scheme() != "https" {
        return None;
    }
    let path = parsed.path().trim_matches('/').trim_end_matches(".git");
    match parsed.host_str()? {
        "dev.azure.com" => {
            let [org, project, "_git", name] = path.split('/').collect::<Vec<_>>()[..] else {
                return None;
            };
            Some(format!("git@ssh.dev.azure.com:v3/{org}/{project}/{name}"))
        }
        // Máy chủ tự dựng cũng theo dạng này. Cổng SSH riêng thì nằm trong cấu hình SSH của người dùng.
        host if path.contains('/') && !host.ends_with(".visualstudio.com") => {
            Some(format!("git@{host}:{path}.git"))
        }
        _ => None,
    }
}

#[derive(Debug, thiserror::Error)]
enum Failure {
    #[error(
        "không có repo ở địa chỉ này, hoặc git trên máy chưa đăng nhập được vào đó. Thử chạy git \
         clone trong Terminal, rồi chọn thư mục vừa chép về"
    )]
    NoAccess,
    #[error("repo không có nhánh này")]
    NoBranch,
    #[error("{0}")]
    Other(String),
}

fn clone(url: &str, branch: &str, stop: &Stop) -> Result<tempfile::TempDir, Failure> {
    let failed =
        |error: std::io::Error| Failure::Other(format!("không chép được repo về máy: {error}"));
    let dir = tempfile::tempdir().map_err(failed)?;
    let mut child = spawn(url, branch, dir.path()).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => Failure::Other(
            "máy này chưa có git. Hãy cài git, hoặc tải repo về rồi chọn thư mục".into(),
        ),
        _ => failed(error),
    })?;
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(failed)? {
            break status;
        }
        if stop.is_stopped() || start.elapsed() > LIMIT {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Failure::Other(format!(
                "quá {} giây mà repo chưa chép xong",
                LIMIT.as_secs()
            )));
        }
        std::thread::sleep(LOOK_AGAIN);
    };
    if status.success() {
        return Ok(dir);
    }
    let mut reason = String::new();
    if let Some(output) = &mut child.stderr {
        let _ = output.take(8192).read_to_string(&mut reason);
    }
    Err(explain(&reason))
}

fn spawn(url: &str, branch: &str, into: &Path) -> std::io::Result<std::process::Child> {
    let mut command = s1post_git::command();
    command
        // Repo của người lạ không được đặt link trỏ ra ngoài, cũng không được gọi trình hỏi mật khẩu.
        .args(["-c", "core.symlinks=false", "-c", "core.askPass="])
        .args([
            "clone",
            "--quiet",
            "--depth",
            "1",
            "--no-tags",
            "--single-branch",
        ])
        .args(["--no-recurse-submodules", "--template="]);
    if !branch.is_empty() {
        command.arg(format!("--branch={branch}"));
    }
    command
        // Từ đây trở đi không còn là tùy chọn, dù địa chỉ có bắt đầu bằng dấu gạch.
        .arg("--")
        .arg(url)
        .arg(into)
        .env("GIT_LFS_SKIP_SMUDGE", "1")
        .env("SSH_ASKPASS_REQUIRE", "never")
        .env_remove("GIT_ASKPASS")
        .env_remove("SSH_ASKPASS")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
}

/// Lời của git có thể nhắc lại địa chỉ kèm mật khẩu, nên chỉ dùng nó để chọn câu trả lời.
fn explain(reason: &str) -> Failure {
    let says = |words: &[&str]| words.iter().any(|word| reason.contains(word));
    if says(&["Remote branch"]) {
        Failure::NoBranch
    } else if says(&[
        "could not read Username",
        "Authentication failed",
        "Permission denied",
        "not found",
        "does not exist",
        "not appear to be a git",
    ]) {
        Failure::NoAccess
    } else if says(&["Could not resolve host", "unable to access", "Connection"]) {
        Failure::Other("không kết nối được tới máy chủ của repo".into())
    } else {
        Failure::Other("git không chép được repo này".into())
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, process::Command};

    use super::*;

    #[test]
    fn a_branch_with_slashes_is_told_apart_from_the_folder_after_it() {
        let dir = tempfile::tempdir().unwrap();
        let git = |args: &[&str]| {
            let ran = Command::new("git")
                .arg("-C")
                .arg(dir.path())
                .args(["-c", "user.name=a", "-c", "user.email=a@a.test"])
                .args(args)
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .output()
                .unwrap();
            assert!(ran.status.success(), "git {args:?}");
        };
        git(&["init", "--quiet", "--initial-branch=main"]);
        git(&["commit", "--quiet", "--allow-empty", "-m", "một"]);
        git(&["switch", "--quiet", "--create", "tinh-nang/moi"]);
        fs::create_dir(dir.path().join("api")).unwrap();
        fs::write(dir.path().join("api/goi.txt"), "x").unwrap();
        git(&["add", "api"]);
        git(&["commit", "--quiet", "-m", "hai"]);
        git(&["switch", "--quiet", "main"]);
        // Trang web cắt nhánh ở dấu gạch chéo đầu tiên.
        let repo = Repo {
            url: format!("file://{}", dir.path().display()),
            name: "kho".into(),
            branch: "tinh-nang".into(),
            inside: "moi/api".into(),
        };
        let set = fetch(&repo, &Stop::default()).unwrap();
        assert_eq!(set.read("goi.txt").unwrap(), b"x");
    }

    #[test]
    fn web_addresses_have_an_ssh_form() {
        assert_eq!(
            ssh_form("https://github.com/a/b"),
            Some("git@github.com:a/b.git".into())
        );
        assert_eq!(
            ssh_form("https://dev.azure.com/o/p/_git/r"),
            Some("git@ssh.dev.azure.com:v3/o/p/r".into())
        );
        assert_eq!(
            ssh_form("https://git.a.test:8443/n/m/b.git"),
            Some("git@git.a.test:n/m/b.git".into())
        );
        assert_eq!(ssh_form("https://o.visualstudio.com/p/_git/r"), None);
        assert_eq!(ssh_form("http://git.a.test/a/b"), None);
        assert_eq!(ssh_form("git@github.com:a/b.git"), None);
    }
}
