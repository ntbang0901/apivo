//! Opens the app from the terminal.

use std::{
    ffi::{OsStr, OsString},
    fs, io,
    path::{self, Path},
    process::{Command, Stdio},
};

use anyhow::{Context, Result, bail, ensure};
use apivo_core::{APP_NAME, is_link_scheme};
use url::Url;

fn no_app() -> String {
    format!("the {APP_NAME} app was not found; install it and open it once first")
}

/// `apivo .` is short for `apivo open .`. A name without a slash is still a command name, so adding
/// commands later does not change what a familiar line means.
pub fn shorthand(mut args: Vec<OsString>) -> Vec<OsString> {
    if args.get(1).is_some_and(|first| is_place(first)) {
        args.insert(1, "open".into());
    }
    args
}

fn is_place(arg: &OsStr) -> bool {
    let text = arg.to_string_lossy();
    if is_address(&text) {
        let scheme = text.split_once(':').map_or("", |(scheme, _)| scheme);
        return is_link_scheme(scheme);
    }
    !text.starts_with('-') && (matches!(&*text, "." | "..") || text.contains(path::is_separator))
}

fn is_address(text: &str) -> bool {
    text.contains("://")
}

pub fn open(targets: &[OsString]) -> Result<u8> {
    let targets = targets.iter().map(|target| place(target));
    let targets = targets.collect::<Result<Vec<_>>>()?;
    let program = std::env::current_exe().context("cannot tell where apivo is")?;
    // The command is usually called through a link on the PATH, while the app sits next to the real program.
    let program = program.canonicalize().unwrap_or(program);
    call(launch(&program, &targets))?;
    Ok(0)
}

fn place(target: &OsStr) -> Result<OsString> {
    let typed = target.to_string_lossy();
    if is_address(&typed) {
        let is_ours = Url::parse(&typed).is_ok_and(|url| leads_somewhere(&url));
        ensure!(is_ours, "{typed} is not a link copied from the app");
        return Ok(target.to_owned());
    }
    match fs::metadata(target) {
        Ok(found) if found.is_dir() => {}
        Ok(_) => {
            bail!("{typed} is a file; only folders and links copied from the app can be opened")
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            bail!("folder {typed} not found")
        }
        Err(error) => return Err(error).context(format!("cannot open {typed}")),
    }
    let target = path::absolute(target).with_context(|| format!("cannot open {typed}"))?;
    Ok(target.into())
}

fn leads_somewhere(url: &Url) -> bool {
    let has = |wanted: &str| url.query_pairs().any(|(name, _)| name == wanted);
    is_link_scheme(url.scheme())
        && url.host_str() == Some("open")
        && has("workspace")
        && has("item")
}

/// A command bundled in the app calls that very app, so two installed copies do not get mixed up.
#[cfg(target_os = "macos")]
fn launch(program: &Path, targets: &[OsString]) -> Command {
    let mut command = Command::new("/usr/bin/open");
    let bundle = program.ancestors().find(|place| {
        let is_app = place.extension().is_some_and(|kind| kind == "app");
        is_app && program.starts_with(place.join("Contents"))
    });
    match bundle {
        Some(bundle) => command.arg("-a").arg(bundle),
        None => command.args(["-b", "dev.apivo.desktop"]),
    };
    command.args(targets);
    command
}

#[cfg(target_os = "macos")]
fn call(mut command: Command) -> Result<()> {
    let done = command.stdin(Stdio::null()).output().with_context(no_app)?;
    ensure!(done.status.success(), "{}", no_app());
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn launch(program: &Path, targets: &[OsString]) -> Command {
    let name = format!("apivo-app{}", std::env::consts::EXE_SUFFIX);
    let beside = program.with_file_name(&name);
    let mut command = Command::new(if beside.is_file() {
        beside
    } else {
        name.into()
    });
    command.args(targets);
    command
}

/// The app keeps running after this command ends, so it must not hold the terminal.
#[cfg(not(target_os = "macos"))]
fn call(mut command: Command) -> Result<()> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .with_context(no_app)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(args: &[&str]) -> Vec<OsString> {
        shorthand(args.iter().map(OsString::from).collect())
    }

    #[test]
    fn a_folder_or_link_alone_means_open() {
        assert_eq!(typed(&["apivo", "."]), ["apivo", "open", "."]);
        assert_eq!(typed(&["apivo", "/tmp"]), ["apivo", "open", "/tmp"]);
        assert_eq!(typed(&["apivo", "./api"]), ["apivo", "open", "./api"]);
        let link = "apivo://open?workspace=a&item=b";
        assert_eq!(typed(&["apivo", link]), ["apivo", "open", link]);
        // Copied before the app was renamed.
        let link = "s1post://open?workspace=a&item=b";
        assert_eq!(typed(&["apivo", link]), ["apivo", "open", link]);
        assert!(place(link.as_ref()).is_ok());
    }

    #[test]
    fn everything_else_is_left_as_typed() {
        for args in [
            &["apivo"][..],
            &["apivo", "run", "./c.json"],
            &["apivo", "send", "https://a.test/"],
            &["apivo", "--help"],
            &["apivo", "nope"],
            &["apivo", "https://a.test/"],
        ] {
            assert_eq!(typed(args), args);
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_opens_the_app_that_carries_this_command() {
        let args = |program: &str| {
            let command = launch(Path::new(program), &["/home/api".into()]);
            assert_eq!(command.get_program(), "/usr/bin/open");
            let args = command
                .get_args()
                .map(|arg| arg.to_str().unwrap().to_owned());
            args.collect::<Vec<_>>()
        };
        assert_eq!(
            args("/Applications/apivo.app/Contents/MacOS/apivo-app"),
            ["-a", "/Applications/apivo.app", "/home/api"]
        );
        assert_eq!(
            args("/usr/local/bin/apivo"),
            ["-b", "dev.apivo.desktop", "/home/api"]
        );
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn the_app_next_to_this_command_is_opened() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir
            .path()
            .join(format!("apivo-app{}", std::env::consts::EXE_SUFFIX));
        std::fs::write(&app, "").unwrap();
        let command = launch(&dir.path().join("apivo"), &["/home/api".into()]);
        assert_eq!(command.get_program(), app);
        let command = launch(Path::new("/nowhere/apivo"), &[]);
        assert_eq!(command.get_program(), "apivo-app");
    }
}
