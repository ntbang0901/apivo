//! App updates: check for a new version, download, install, relaunch. Nothing is downloaded or
//! installed until the user clicks.

use std::{
    env, mem,
    path::Path,
    sync::{Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use serde::Serialize;
use tauri::{AppHandle, Manager, State, ipc::Channel};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

use crate::frame;

const CHECK_LIMIT: Duration = Duration::from_secs(20);
const CONNECT_LIMIT: Duration = Duration::from_secs(15);
/// Nothing reports a connection that drops midway, so a long silence counts as a failure.
const SILENCE_LIMIT: Duration = Duration::from_secs(30);

#[derive(Default)]
pub struct Updates(Mutex<Step>);

#[derive(Default)]
enum Step {
    #[default]
    Unknown,
    Found(Box<Update>),
    Working,
    Ready(Box<Ready>),
}

struct Ready {
    news: News,
    /// The Windows installer only runs once the app has quit. Elsewhere the new version is already in place.
    waiting: Option<(Update, Vec<u8>)>,
    /// The user clicked relaunch, not just quit.
    relaunch: bool,
}

/// The new version, as the UI needs to know it.
#[derive(Clone, Serialize)]
pub struct News {
    version: String,
    notes: String,
    /// Installed, only the relaunch is left.
    ready: bool,
}

/// Why it failed. The UI words the message from `kind`.
#[derive(Debug, Serialize, PartialEq)]
pub struct Problem {
    kind: Kind,
    detail: String,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
enum Kind {
    /// The release server could not be reached.
    Offline,
    /// The downloaded package is not signed by this project.
    Untrusted,
    /// There is no package for this machine.
    Unsupported,
    /// The app is running from a read-only place, such as a freshly opened `.dmg`.
    ReadOnly,
    /// The user refused permission to install.
    Denied,
    /// Another window is downloading.
    Busy,
    Other,
}

impl From<Kind> for Problem {
    fn from(kind: Kind) -> Self {
        Self {
            kind,
            detail: String::new(),
        }
    }
}

impl From<Error> for Problem {
    fn from(error: Error) -> Self {
        let kind = match &error {
            Error::Reqwest(_) | Error::Network(_) | Error::ReleaseNotFound => Kind::Offline,
            Error::Minisign(_)
            | Error::Base64(_)
            | Error::SignatureUtf8(_)
            | Error::SignedVersionMismatch { .. }
            | Error::MissingSignedVersion => Kind::Untrusted,
            Error::UnsupportedArch
            | Error::UnsupportedOs
            | Error::TargetNotFound(_)
            | Error::TargetsNotFound(_) => Kind::Unsupported,
            Error::AuthenticationFailed => Kind::Denied,
            Error::Io(error) => match error.kind() {
                std::io::ErrorKind::PermissionDenied => Kind::Denied,
                std::io::ErrorKind::ReadOnlyFilesystem => Kind::ReadOnly,
                _ => Kind::Other,
            },
            _ => Kind::Other,
        };
        Self {
            kind,
            detail: error.to_string(),
        }
    }
}

impl Updates {
    fn step(&self) -> MutexGuard<'_, Step> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn ready(&self) -> Option<News> {
        match &*self.step() {
            Step::Ready(ready) => Some(ready.news.clone()),
            _ => None,
        }
    }

    /// Claims the install. Other windows asking meanwhile are told it is busy.
    fn begin(&self) -> Result<Update, Problem> {
        let mut step = self.step();
        match mem::replace(&mut *step, Step::Working) {
            Step::Found(update) => Ok(*update),
            Step::Working => Err(Kind::Busy.into()),
            other => {
                *step = other;
                Err(Kind::Other.into())
            }
        }
    }
}

fn news_of(update: &Update, ready: bool) -> News {
    News {
        version: update.version.clone(),
        notes: update.body.clone().unwrap_or_default(),
        ready,
    }
}

/// Asks the release server. `None` means this is the latest version.
#[tauri::command]
pub async fn check_update(
    handle: AppHandle,
    updates: State<'_, Updates>,
) -> Result<Option<News>, Problem> {
    if let Some(news) = updates.ready() {
        return Ok(Some(news));
    }
    let updater = handle
        .updater_builder()
        .timeout(CHECK_LIMIT)
        .configure_client(|client| {
            client
                .connect_timeout(CONNECT_LIMIT)
                .read_timeout(SILENCE_LIMIT)
        })
        .build()?;
    let found = updater.check().await?;
    let news = found.as_ref().map(|update| news_of(update, false));
    let mut step = updates.step();
    if matches!(*step, Step::Unknown | Step::Found(_)) {
        *step = found.map_or(Step::Unknown, |update| Step::Found(Box::new(update)));
    }
    Ok(news)
}

/// Downloads and installs the new version. `progress` receives the percentage downloaded.
#[tauri::command]
pub async fn install_update(
    updates: State<'_, Updates>,
    progress: Channel<u8>,
) -> Result<(), Problem> {
    let update = updates.begin()?;
    let done = put_in_place(&update, &progress).await;
    let mut step = updates.step();
    match done {
        Ok(package) => {
            *step = Step::Ready(Box::new(Ready {
                news: news_of(&update, true),
                waiting: package.map(|package| (update, package)),
                relaunch: false,
            }));
            Ok(())
        }
        Err(problem) => {
            // Keep the update that was found so a retry works right away.
            *step = Step::Found(Box::new(update));
            Err(problem)
        }
    }
}

/// Returns the package still to be installed at quit, if any.
async fn put_in_place(update: &Update, progress: &Channel<u8>) -> Result<Option<Vec<u8>>, Problem> {
    if env::current_exe().is_ok_and(|program| is_borrowed(&program)) {
        return Err(Kind::ReadOnly.into());
    }
    let (mut received, mut told) = (0, None);
    let package = update
        .download(
            |size, whole| {
                received += size as u64;
                let percent = percent_of(received, whole);
                if percent != told {
                    told = percent;
                    let _ = progress.send(percent.unwrap_or_default());
                }
            },
            || {},
        )
        .await?;
    if cfg!(windows) {
        return Ok(Some(package));
    }
    let update = update.clone();
    // Unpacking and asking permission can take long, so do not hold a thread that serves other work.
    tauri::async_runtime::spawn_blocking(move || update.install(package))
        .await
        .map_err(|error| Problem {
            kind: Kind::Other,
            detail: error.to_string(),
        })??;
    Ok(None)
}

fn percent_of(received: u64, whole: Option<u64>) -> Option<u8> {
    let whole = whole.filter(|whole| *whole > 0)?;
    u8::try_from(received.min(whole) * 100 / whole).ok()
}

/// macOS runs a freshly downloaded app from a read-only temporary copy until it is moved to Applications.
fn is_borrowed(program: &Path) -> bool {
    cfg!(target_os = "macos")
        && (program.starts_with("/Volumes")
            || program
                .components()
                .any(|part| part.as_os_str() == "AppTranslocation"))
}

/// Quits as the user would, so every window saves what was typed, then [`finish`] opens the new version.
#[tauri::command]
pub fn restart_to_update(handle: AppHandle, updates: State<'_, Updates>) -> Result<(), Problem> {
    match &mut *updates.step() {
        Step::Ready(ready) => ready.relaunch = true,
        _ => return Err(Kind::Other.into()),
    }
    frame::quit(&handle);
    Ok(())
}

/// The app is about to exit: run the pending installer, and relaunch if the user asked to.
pub fn finish(handle: &AppHandle) {
    let step = mem::take(&mut *handle.state::<Updates>().step());
    let Step::Ready(ready) = step else { return };
    let Ready {
        waiting, relaunch, ..
    } = *ready;
    if !relaunch && waiting.is_none() {
        return;
    }
    // If the new instance still sees this one, it only brings it up and exits.
    #[cfg(not(feature = "selftest"))]
    tauri_plugin_single_instance::destroy(handle);
    if let Some((update, package)) = waiting {
        // On Windows this call runs the installer and exits the app, so it only returns here on failure.
        if let Err(error) = update.restart_after_install(relaunch).install(package) {
            crate::note(
                handle,
                &format!("could not start the installer of the new version: {error}"),
            );
        }
    }
    if relaunch {
        handle.cleanup_before_exit();
        tauri::process::restart(&handle.env());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_is_a_whole_percent_and_never_passes_the_end() {
        assert_eq!(percent_of(0, Some(200)), Some(0));
        assert_eq!(percent_of(99, Some(200)), Some(49));
        assert_eq!(percent_of(200, Some(200)), Some(100));
        assert_eq!(percent_of(300, Some(200)), Some(100));
        assert_eq!(percent_of(300, Some(0)), None);
        assert_eq!(percent_of(300, None), None);
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn an_app_that_was_not_moved_out_of_its_download_cannot_be_replaced() {
        let borrowed = |path: &str| is_borrowed(Path::new(path));
        assert!(borrowed(
            "/Volumes/apivo/apivo.app/Contents/MacOS/s1post-app"
        ));
        assert!(borrowed(
            "/private/var/folders/ab/T/AppTranslocation/1F/d/apivo.app/Contents/MacOS/s1post-app"
        ));
        assert!(!borrowed(
            "/Applications/apivo.app/Contents/MacOS/s1post-app"
        ));
        assert!(!borrowed(
            "/Users/a/Applications/apivo.app/Contents/MacOS/s1post-app"
        ));
    }

    #[test]
    fn a_package_that_is_not_ours_is_told_apart_from_a_lost_connection() {
        let kind = |error: Error| Problem::from(error).kind;
        assert_eq!(kind(Error::MissingSignedVersion), Kind::Untrusted);
        assert_eq!(kind(Error::Network("404".into())), Kind::Offline);
        assert_eq!(kind(Error::AuthenticationFailed), Kind::Denied);
        assert_eq!(
            kind(Error::TargetNotFound("linux-riscv64".into())),
            Kind::Unsupported
        );
    }

    #[test]
    fn only_a_version_that_was_found_can_be_installed() {
        let updates = Updates::default();
        assert_eq!(updates.begin().err().unwrap().kind, Kind::Other);
        *updates.step() = Step::Working;
        assert_eq!(updates.begin().err().unwrap().kind, Kind::Busy);
        assert!(matches!(*updates.step(), Step::Working));
    }
}
