//! The socket the running app listens on for `apivo mcp`: this user only, no network.

use std::path::{Path, PathBuf};

/// macOS refuses a socket path of 104 bytes.
const LONGEST_PATH: usize = 100;

/// Where the app listens, and where `apivo mcp` looks, for the app keeping its data in `data_dir`.
pub fn socket_path(data_dir: &Path) -> PathBuf {
    let beside = data_dir.join("agent.sock");
    if beside.as_os_str().len() <= LONGEST_PATH {
        return beside;
    }
    let hash = apivo_local::script_hash(&data_dir.to_string_lossy());
    let short: String = hash
        .iter()
        .take(8)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    PathBuf::from(format!("/tmp/apivo-{}/{short}.sock", user()))
}

#[cfg(unix)]
fn user() -> u32 {
    rustix::process::getuid().as_raw()
}

#[cfg(not(unix))]
fn user() -> u32 {
    0
}

#[cfg(not(unix))]
impl crate::App {
    /// Agents reach the app through a Unix socket only, so nothing listens here.
    pub fn listen_for_agents(&self) {}
}

#[cfg(unix)]
mod unix {
    use std::{
        fs, io,
        os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, PermissionsExt},
        path::Path,
        time::Duration,
    };

    use apivo_agent::wire::{Answer, Call, LONGEST_LINE, Outcome, VERSION};
    use tokio::{
        io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
        net::{UnixListener, UnixStream, unix::OwnedWriteHalf},
        sync::{mpsc, watch},
    };

    use super::{socket_path, user};
    use crate::{App, app::WeakApp, space::lock};

    /// How soon to try again when another copy of the app, about to close, still listens.
    const RETRY: Duration = Duration::from_secs(1);
    const RESTART: &str = "Restart your agent session to use the updated app.";

    impl App {
        /// Opens the door for agents while the setting allows it. Needs a Tokio runtime.
        pub fn listen_for_agents(&self) {
            let changed = self.agents().settings_changed.subscribe();
            let task = tokio::spawn(keep_open(self.downgrade(), changed));
            if let Some(old) = lock(&self.agents().gate).replace(task.abort_handle()) {
                old.abort();
            }
        }
    }

    async fn keep_open(app: WeakApp, mut changed: watch::Receiver<()>) {
        // The door comes first: its file must go before the listener does, or it could remove the file
        // of a copy that took over in between.
        let mut listener: Option<(Door, UnixListener)> = None;
        let mut told = String::new();
        loop {
            let Some(open) = app.upgrade() else { return };
            let wanted = open.settings().agents.enabled;
            match (wanted, &listener) {
                (true, None) => {
                    let path = socket_path(open.data_dir());
                    match listen(&path) {
                        Ok(new) => listener = Some((Door(path), new)),
                        Err(error) => {
                            let why = format!("agents cannot connect: {error}");
                            if why != told {
                                open.diary().note(&why);
                                told = why;
                            }
                        }
                    }
                }
                (false, Some(_)) => {
                    listener = None;
                    open.stop_agents(None, None);
                }
                _ => {}
            }
            drop(open);
            let accepted = async {
                match &listener {
                    Some((_, listener)) => listener.accept().await,
                    None if wanted => Err(io::ErrorKind::NotConnected.into()),
                    None => std::future::pending().await,
                }
            };
            tokio::select! {
                accepted = accepted => match accepted {
                    Ok((stream, _)) => if let Some(app) = app.upgrade() {
                        tokio::spawn(serve(app, stream));
                    },
                    Err(_) => tokio::time::sleep(RETRY).await,
                },
                changed = changed.changed() => if changed.is_err() {
                    return;
                },
            }
        }
    }

    /// Removes the socket file when the door closes.
    struct Door(std::path::PathBuf);

    impl Drop for Door {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    fn listen(path: &Path) -> io::Result<UnixListener> {
        let dir = path.parent().ok_or(io::ErrorKind::NotFound)?;
        if !dir.exists() {
            fs::DirBuilder::new().mode(0o700).create(dir)?;
        }
        // Someone else's folder could hold a socket that pretends to be the app's.
        let found = fs::symlink_metadata(dir)?;
        if !found.is_dir() || found.uid() != user() || found.mode() & 0o077 != 0 {
            let why = "the folder for the socket is not private to this user";
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, why));
        }
        if fs::symlink_metadata(path).is_ok_and(|one| one.file_type().is_socket()) {
            if std::os::unix::net::UnixStream::connect(path).is_ok() {
                let why = "another copy of the app already listens";
                return Err(io::Error::new(io::ErrorKind::AddrInUse, why));
            }
            fs::remove_file(path)?;
        }
        let listener = UnixListener::bind(path)?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
        Ok(listener)
    }

    /// Whether the other end runs as this user.
    fn is_mine(uid: u32) -> bool {
        uid == user()
    }

    async fn reply(write: &mut OwnedWriteHalf, answer: &Answer) -> io::Result<()> {
        let mut line = serde_json::to_string(answer)?;
        line.push('\n');
        write.write_all(line.as_bytes()).await
    }

    async fn serve(app: App, stream: UnixStream) {
        if !stream.peer_cred().is_ok_and(|peer| is_mine(peer.uid())) {
            return;
        }
        let (read, mut write) = stream.into_split();
        let mut read = BufReader::new(read);
        let mut first = Vec::new();
        let mut limited = (&mut read).take(LONGEST_LINE as u64);
        if limited.read_until(b'\n', &mut first).await.is_err() || !first.ends_with(b"\n") {
            return;
        }
        // Anything that is not the line protocol, such as HTTP, is closed without a word.
        let Ok(call) = serde_json::from_slice::<Call>(&first) else {
            return;
        };
        if call.apivo != VERSION || call.version != env!("CARGO_PKG_VERSION") {
            let told = Answer::Result(Outcome::failed(RESTART));
            let _ = reply(&mut write, &told).await;
            return;
        }
        let mut rest = [0; 64];
        if call.tool.is_empty() {
            // The connection lives as long as the agent does.
            while read.read(&mut rest).await.is_ok_and(|count| count > 0) {}
            app.stop_agents(None, Some(&call.session));
            return;
        }
        let (progress, mut lines) = mpsc::unbounded_channel();
        let working = app.call_tool(call, None, Some(progress));
        let mut working = std::pin::pin!(working);
        loop {
            tokio::select! {
                outcome = &mut working => {
                    let _ = reply(&mut write, &Answer::Result(outcome)).await;
                    return;
                }
                Some(line) = lines.recv() => {
                    if reply(&mut write, &Answer::Progress(line)).await.is_err() {
                        return;
                    }
                }
                // Closing the connection cancels the call: dropping `working` closes its question.
                count = read.read(&mut rest) => if !count.is_ok_and(|count| count > 0) {
                    return;
                },
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn only_this_user_passes_and_the_socket_is_private() {
            assert!(is_mine(user()));
            assert!(!is_mine(user().wrapping_add(1)));
            let dir = tempfile::tempdir().unwrap();
            fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o700)).unwrap();
            let runtime = tokio::runtime::Runtime::new().unwrap();
            let _on = runtime.enter();
            let path = dir.path().join("agent.sock");
            let listener = listen(&path).unwrap();
            assert_eq!(fs::metadata(&path).unwrap().mode() & 0o777, 0o600);
            assert!(listen(&path).is_err(), "the running app keeps its socket");
            drop(listener);
            // A crash leaves the file behind; nobody answers, so it is taken over.
            assert!(listen(&path).is_ok());
            fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o755)).unwrap();
            assert!(listen(&dir.path().join("other.sock")).is_err());
        }

        #[test]
        fn a_long_data_folder_gets_a_short_socket_path() {
            let long = Path::new("/").join("x".repeat(200));
            let path = socket_path(&long);
            assert!(
                path.as_os_str().len() <= super::super::LONGEST_PATH,
                "{path:?}"
            );
            assert_eq!(socket_path(Path::new("/a")), Path::new("/a/agent.sock"));
        }
    }
}
