//! Collects content from everything the user can hand over: paths, pasted text, dropped files, web
//! addresses, Git repositories.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};

use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use ts_rs::TS;
use url::Url;

use super::{
    Stop, archive,
    files::{FileSet, Files, TOO_BIG, read_up_to},
    git,
    page::Page,
    web::{self, Address, Downloader},
};
use crate::Error;

#[derive(Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ImportSource {
    /// A file or folder on this machine.
    Path { path: String },
    /// Pasted text: file content, a cURL command, a web address, a repository address or a path.
    Text {
        text: String,
        /// The branch and folder the user chose for a repository address, replacing what the
        /// address says.
        #[ts(optional)]
        branch: Option<String>,
        #[ts(optional)]
        folder: Option<String>,
    },
    /// A dropped file. `name` includes folders when a whole folder was dropped; `content` is
    /// base64.
    File { name: String, content: String },
}

/// What was collected, with the index of its source. Adding a source later does not renumber the
/// earlier ones, so a file keeps its ID across reads.
pub type Found = (usize, Gathered);

/// One broken place must not break the others, so an error is a result too.
pub enum Gathered {
    Set(FileSet),
    Failed { name: String, message: String },
}

/// Builds the client that downloads from web addresses, following the caller's network settings.
/// The inner error means the settings cannot be used yet.
pub type Connect<'a> = dyn Fn() -> Result<Result<Downloader, String>, Error> + Send + Sync + 'a;

pub async fn gather(
    connect: &Connect<'_>,
    sources: Vec<ImportSource>,
    stop: &Arc<Stop>,
) -> Result<Vec<Found>, Error> {
    let mut found = vec![];
    let mut paths = vec![];
    let mut dropped = vec![];
    for (index, source) in sources.into_iter().enumerate() {
        match source {
            ImportSource::Path { path } => paths.push((index, home_path(&path))),
            ImportSource::File { name, content } => match STANDARD.decode(content) {
                Ok(bytes) => dropped.push((index, name.trim_start_matches('/').to_owned(), bytes)),
                Err(_) => return Err(Error::invalid("the uploaded file content is corrupted")),
            },
            ImportSource::Text {
                text,
                branch,
                folder,
            } => match (typed_path(&text), web::address(text.trim())) {
                (Some(path), _) => paths.push((index, path)),
                (None, Some(Address::Repo(repo))) => {
                    let repo = chosen(repo, branch, folder);
                    found.push((index, from_repo(repo, stop).await?));
                }
                // The user chose a branch or folder, so this address is a repository even if it does not read so.
                (None, Some(Address::File { .. })) if branch.is_some() || folder.is_some() => {
                    let repo = web::repo_at(text.trim())
                        .ok_or_else(|| Error::invalid("this address is not a Git repository"))?;
                    let repo = chosen(repo, branch, folder);
                    found.push((index, from_repo(repo, stop).await?));
                }
                (None, Some(Address::File { url, name, repo })) => {
                    let one = match connect()? {
                        Ok(downloader) => from_link(name, &url, downloader, stop.clone()).await,
                        Err(message) => Gathered::Failed { name, message },
                    };
                    let repo = repo.filter(|_| needs_login(&one)).or_else(|| match &one {
                        Gathered::Set(set) => web::repo_behind(text.trim(), set.web_page()?),
                        Gathered::Failed { .. } => None,
                    });
                    let one = match repo {
                        Some(repo) => match from_repo(chosen(repo, branch, folder), stop).await? {
                            Gathered::Set(set) => Gathered::Set(set),
                            Gathered::Failed { .. } => one,
                        },
                        None => one,
                    };
                    found.push((index, one));
                }
                (None, None) if is_path(&text) => {
                    let message = "there is no file or folder at this path".into();
                    let name = text.trim().to_owned();
                    found.push((index, Gathered::Failed { name, message }));
                }
                (None, None) => {
                    found.push((index, from_bytes(String::new(), text.into_bytes())));
                }
            },
        }
    }
    let stop = stop.clone();
    let rest = tokio::task::spawn_blocking(move || {
        let mut found = from_paths(paths, &stop);
        found.extend(from_dropped(dropped));
        found
    });
    found.extend(rest.await?);
    found.sort_by_key(|(index, _)| *index);
    Ok(found)
}

fn chosen(repo: web::Repo, branch: Option<String>, folder: Option<String>) -> web::Repo {
    let typed = |text: Option<String>| text.map(|text| text.trim().to_owned());
    // Empty text is a choice too: the default branch, or the whole repository.
    web::Repo {
        branch: typed(branch).unwrap_or(repo.branch),
        inside: typed(folder).unwrap_or(repo.inside),
        ..repo
    }
}

async fn from_repo(repo: web::Repo, stop: &Arc<Stop>) -> Result<Gathered, Error> {
    let stop = stop.clone();
    let name = repo.name.clone();
    let cloned = tokio::task::spawn_blocking(move || git::fetch(&repo, &stop)).await?;
    Ok(cloned.map_or_else(|message| Gathered::Failed { name, message }, Gathered::Set))
}

/// Could not download, or only a sign-in page came back.
fn needs_login(found: &Gathered) -> bool {
    match found {
        Gathered::Failed { .. } => true,
        Gathered::Set(set) => set.web_page().is_some(),
    }
}

/// People often paste a path instead of using the file picker.
fn typed_path(text: &str) -> Option<PathBuf> {
    let line = text.trim().trim_matches(['"', '\'']);
    if line.contains('\n') {
        return None;
    }
    if line.starts_with("file://") {
        // Browsers copy paths in this form. A repository is still left to git.
        let path = Url::parse(line).ok()?.to_file_path().ok()?;
        let is_repo = ["HEAD", ".git"].iter().any(|name| path.join(name).exists());
        return (path.exists() && !is_repo).then_some(path);
    }
    let path = home_path(line);
    (path.is_absolute() && path.exists()).then_some(path)
}

/// A line that looks like a path, whether or not anything is there.
fn is_path(text: &str) -> bool {
    let line = text.trim().trim_matches(['"', '\'']);
    let is_comment = line.starts_with("//") || line.starts_with("/*");
    !line.contains('\n') && !is_comment && (line.starts_with('/') || line.starts_with("~/"))
}

fn home_path(text: &str) -> PathBuf {
    match (text.strip_prefix("~/"), std::env::home_dir()) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => PathBuf::from(text),
    }
}

fn from_paths(paths: Vec<(usize, PathBuf)>, stop: &Stop) -> Vec<Found> {
    let mut found = vec![];
    // Files of the same folder are read together, so one can refer to another.
    let mut together: Vec<(usize, PathBuf, Vec<String>)> = vec![];
    for (index, path) in paths {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let failed = |error: std::io::Error| Gathered::Failed {
            name: name.clone(),
            message: explain(&error),
        };
        if path.is_dir() {
            let set = FileSet::folder(path, stop);
            found.push((index, set.map_or_else(failed, Gathered::Set)));
            continue;
        }
        match starts_like_zip(&path) {
            Err(error) => found.push((index, failed(error))),
            Ok(true) => {
                let bytes = read_up_to(&path, TOO_BIG);
                let one = bytes.map_or_else(failed, |bytes| from_bytes(name.clone(), bytes));
                found.push((index, one));
            }
            Ok(false) => {
                let dir = path.parent().unwrap_or(Path::new("/")).to_owned();
                match together.iter_mut().find(|(_, known, _)| *known == dir) {
                    Some((_, _, names)) if names.contains(&name) => {}
                    Some((_, _, names)) => names.push(name),
                    None => together.push((index, dir, vec![name])),
                }
            }
        }
    }
    found.extend(
        together
            .into_iter()
            .map(|(index, dir, names)| (index, Gathered::Set(FileSet::exact(dir, names)))),
    );
    found
}

fn starts_like_zip(path: &Path) -> std::io::Result<bool> {
    let mut head = [0; 4];
    let mut file = std::fs::File::open(path)?;
    let is_whole = std::io::Read::read_exact(&mut file, &mut head).is_ok();
    let name = path.to_string_lossy();
    Ok(is_whole && archive::is_zip(&name, &head))
}

/// Files inside a dropped folder are prefixed with its name, single dropped files are not.
fn from_dropped(files: Vec<(usize, String, Vec<u8>)>) -> Vec<Found> {
    let mut found = vec![];
    let mut sets: [Option<(usize, Files)>; 2] = [None, None];
    for (index, name, bytes) in files {
        if archive::is_zip(&name, &bytes) {
            found.push((index, from_bytes(name, bytes)));
            continue;
        }
        let set = &mut sets[usize::from(name.contains('/'))];
        let (_, files) = set.get_or_insert_with(|| (index, BTreeMap::new()));
        add_beside(files, name, bytes);
    }
    let [loose, inside] = sets;
    for (set, is_exact) in [(loose, true), (inside, false)] {
        found.extend(set.map(|(index, files)| {
            let set = FileSet::memory(String::new(), files, is_exact);
            (index, Gathered::Set(set))
        }));
    }
    found
}

/// Two different files dropped from two places can share a name. Identical content too means the
/// same file was dropped twice.
fn add_beside(files: &mut Files, name: String, bytes: Vec<u8>) {
    let start = name.rfind('/').map_or(0, |at| at + 1);
    let dot = name[start..].rfind('.').filter(|at| *at > 0);
    let (stem, extension) = name.split_at(dot.map_or(name.len(), |at| start + at));
    let mut free = name.clone();
    let mut count = 2;
    while let Some(known) = files.get(&free) {
        if *known == bytes {
            return;
        }
        free = format!("{stem} ({count}){extension}");
        count += 1;
    }
    files.insert(free, bytes);
}

/// A downloaded file may refer to files next to it, so keep the way to download for reading them
/// later.
async fn from_link(name: String, link: &str, from: Downloader, stop: Arc<Stop>) -> Gathered {
    let (bytes, landed) = match from.get(link).await {
        Ok(found) => found,
        Err(message) => return Gathered::Failed { name, message },
    };
    if archive::is_zip(&name, &bytes) {
        return from_bytes(name, bytes);
    }
    let (Ok(pasted), Ok(mut url)) = (Url::parse(link), Url::parse(&landed)) else {
        return from_bytes(name, bytes);
    };
    if url.origin() == pasted.origin() {
        let _ = url.set_username(pasted.username());
        let _ = url.set_password(pasted.password());
    }
    // Formats read files on a blocking thread, so waiting for the network there is fine.
    let runtime = tokio::runtime::Handle::current();
    let fetch = move |url: &Url| {
        if stop.is_stopped() {
            return Err("cancelled".to_owned());
        }
        let found = runtime.block_on(from.get(url.as_str()));
        found.map(|(bytes, _)| bytes)
    };
    let page = Page::new(name, bytes, url, fetch).given_as(pasted);
    Gathered::Set(FileSet::page(page))
}

fn from_bytes(name: String, bytes: Vec<u8>) -> Gathered {
    if bytes.len() as u64 > TOO_BIG {
        let message = format!("the file is larger than {} MB", TOO_BIG / 1024 / 1024);
        return Gathered::Failed { name, message };
    }
    if archive::is_zip(&name, &bytes) {
        return match archive::unpack(&bytes) {
            Ok(files) => Gathered::Set(FileSet::memory(name, files, false)),
            Err(message) => Gathered::Failed { name, message },
        };
    }
    Gathered::Set(FileSet::memory(
        String::new(),
        BTreeMap::from([(name, bytes)]),
        true,
    ))
}

pub fn explain(error: &std::io::Error) -> String {
    match error.kind() {
        std::io::ErrorKind::NotFound => {
            "file not found. It may have been moved, renamed or deleted".into()
        }
        std::io::ErrorKind::PermissionDenied => "the app is not allowed to read this file".into(),
        _ => format!("could not read: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_user_typed_replaces_the_address_even_when_left_empty() {
        let repo = |branch: &str, inside: &str| web::Repo {
            url: "https://a.test/r.git".into(),
            name: "r".into(),
            branch: branch.into(),
            inside: inside.into(),
        };
        let kept = chosen(repo("dev", "api"), None, None);
        assert_eq!((kept.branch.as_str(), kept.inside.as_str()), ("dev", "api"));
        let whole = chosen(repo("dev", "api"), Some(" ".into()), Some(String::new()));
        assert_eq!((whole.branch.as_str(), whole.inside.as_str()), ("", ""));
    }
}
