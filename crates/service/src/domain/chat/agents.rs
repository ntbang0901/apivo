//! The agents this machine has: found through the terminal's `PATH`, told apart by version, and for
//! Codex completed by a bridge installed when the user asks for it.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{ApiError, App};

/// An agent that hangs on `--version` counts as not working.
const PATIENCE: Duration = Duration::from_secs(20);
const INSTALL: Duration = Duration::from_secs(5 * 60);

/// The package and lock the Codex bridge is installed from, so its version and checksums are fixed
/// by the release of the app.
const PACKAGE: &str = include_str!("bridges/codex/package.json");
const LOCK: &str = include_str!("bridges/codex/package-lock.json");
const BRIDGE: &str = "node_modules/@agentclientprotocol/codex-acp";
const BRIDGE_VERSION: &str = "2.18.0";

pub(crate) struct Known {
    pub id: &'static str,
    pub name: &'static str,
    command: &'static str,
    /// The oldest version that works, when the version tells.
    oldest: Option<&'static str>,
    /// The oldest Node needed, when it runs on Node.
    node: Option<u32>,
    bridged: bool,
    /// Typed in a terminal to sign in.
    sign_in: &'static str,
    page: &'static str,
}

pub(crate) const KNOWN: [Known; 3] = [
    Known {
        id: "codex",
        name: "Codex",
        command: "codex",
        oldest: Some("0.166.0"),
        node: Some(20),
        bridged: true,
        sign_in: "codex login",
        page: "https://developers.openai.com/codex/cli",
    },
    Known {
        id: "gemini",
        name: "Gemini CLI",
        command: "gemini",
        oldest: None,
        node: Some(20),
        bridged: false,
        sign_in: "gemini",
        page: "https://github.com/google-gemini/gemini-cli",
    },
    Known {
        id: "opencode",
        name: "OpenCode",
        command: "opencode",
        oldest: Some("1.0.0"),
        node: None,
        bridged: false,
        sign_in: "opencode auth login",
        page: "https://opencode.ai/docs",
    },
];

pub(crate) fn known(id: &str) -> Result<&'static Known, ApiError> {
    KNOWN
        .iter()
        .find(|one| one.id == id)
        .ok_or_else(|| ApiError::invalid("there is no agent of that kind"))
}

/// What stands between the user and talking to an agent. Each has one next step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum AgentState {
    Ready,
    /// Not on the `PATH`.
    Missing,
    Outdated,
    /// Node is missing or too old.
    NeedsNode,
    /// Codex speaks the protocol only through a bridge that is not installed yet.
    NeedsBridge,
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ChatAgent {
    pub id: String,
    pub name: String,
    pub state: AgentState,
    pub version: Option<String>,
    /// The version needed, of the agent when outdated, of Node when that is missing.
    pub needs: Option<String>,
    /// Typed in a terminal to sign in.
    pub sign_in: String,
    /// Where to get it.
    pub page: String,
    /// For the bridge: the package, its version, where it comes from and where it goes.
    pub bridge: Option<ChatBridge>,
}

#[derive(Clone, Debug, Serialize, TS)]
pub(crate) struct ChatBridge {
    pub package: String,
    pub version: String,
    pub source: String,
    pub folder: String,
}

/// How to start an agent that is ready.
pub(crate) struct Start {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    pub env: Vec<(&'static str, OsString)>,
}

fn find(path: &[PathBuf], name: &str) -> Option<PathBuf> {
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    path.iter()
        .map(|dir| dir.join(&file))
        .find(|one| one.is_file())
}

/// Runs a program for its output, with the same `PATH` it was found on.
async fn output(program: &Path, args: &[&str], path: &[PathBuf]) -> Option<String> {
    let mut command = tokio::process::Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .env("PATH", std::env::join_paths(path).unwrap_or_default());
    let done = tokio::time::timeout(PATIENCE, command.output()).await;
    let done = done.ok()?.ok()?;
    let printed = [done.stdout, done.stderr].concat();
    done.status
        .success()
        .then(|| String::from_utf8_lossy(&printed).into_owned())
}

/// The first `x.y.z` in the text.
fn version_in(text: &str) -> Option<String> {
    text.split(|one: char| !(one.is_ascii_digit() || one == '.'))
        .map(|word| word.trim_matches('.'))
        .find(|word| word.split('.').count() >= 3 && !word.contains(".."))
        .map(str::to_owned)
}

fn numbers(version: &str) -> Vec<u64> {
    version
        .split('.')
        .map(|one| one.parse().unwrap_or(0))
        .collect()
}

fn bridge_folder(app: &App) -> PathBuf {
    app.data_dir().join("agents").join("codex")
}

/// Installed, and from the lock this release carries.
fn has_bridge(app: &App) -> bool {
    let folder = bridge_folder(app);
    let (_, lock) = app.bridge_manifest();
    folder.join(BRIDGE).join("dist/index.js").is_file()
        && std::fs::read_to_string(folder.join("package-lock.json")).is_ok_and(|one| one == lock)
}

struct Node {
    program: PathBuf,
    major: u64,
}

async fn node(path: &[PathBuf]) -> Option<Node> {
    let program = find(path, "node")?;
    let version = version_in(&output(&program, &["--version"], path).await?)?;
    Some(Node {
        major: numbers(&version)[0],
        program,
    })
}

async fn describe(app: &App, known: &Known, path: &[PathBuf], node: Option<&Node>) -> ChatAgent {
    let mut agent = ChatAgent {
        id: known.id.into(),
        name: known.name.into(),
        state: AgentState::Ready,
        version: None,
        needs: None,
        sign_in: known.sign_in.into(),
        page: known.page.into(),
        bridge: known.bridged.then(|| ChatBridge {
            package: "@agentclientprotocol/codex-acp".into(),
            version: BRIDGE_VERSION.into(),
            source: "registry.npmjs.org".into(),
            folder: bridge_folder(app).display().to_string(),
        }),
    };
    if app.fake_agent().is_some() {
        return agent;
    }
    let Some(program) = find(path, known.command) else {
        agent.state = AgentState::Missing;
        return agent;
    };
    // An agent on Node does not even print its version without it.
    if let Some(needed) = known.node
        && node.is_none_or(|node| node.major < u64::from(needed))
    {
        agent.state = AgentState::NeedsNode;
        agent.needs = Some(needed.to_string());
        return agent;
    }
    agent.version = output(&program, &["--version"], path)
        .await
        .as_deref()
        .and_then(version_in);
    let is_old = match (known.oldest, &agent.version) {
        (Some(oldest), Some(found)) => numbers(found) < numbers(oldest),
        (Some(_), None) => true,
        // Gemini tells by what it offers, as the flag's first version is not written down.
        (None, _) => !output(&program, &["--help"], path)
            .await
            .is_some_and(|help| help.contains("--acp")),
    };
    if is_old {
        agent.state = AgentState::Outdated;
        agent.needs = known.oldest.map(str::to_owned);
    } else if known.bridged && !has_bridge(app) {
        agent.state = AgentState::NeedsBridge;
    }
    agent
}

pub(crate) async fn detect(app: &App, path: &[PathBuf]) -> Vec<ChatAgent> {
    let node = node(path).await;
    let each = |known: &'static Known| describe(app, known, path, node.as_ref());
    let (codex, gemini, opencode) = tokio::join!(each(&KNOWN[0]), each(&KNOWN[1]), each(&KNOWN[2]));
    vec![codex, gemini, opencode]
}

/// The command starting an agent found ready.
pub(crate) async fn start(app: &App, known: &Known, path: &[PathBuf]) -> Result<Start, ApiError> {
    if let Some(fake) = app.fake_agent() {
        return Ok(Start {
            program: fake,
            args: vec!["--as".into(), known.id.into()],
            env: vec![],
        });
    }
    let node = node(path).await;
    let found = describe(app, known, path, node.as_ref()).await;
    let ready = found.state == AgentState::Ready;
    let program = find(path, known.command).filter(|_| ready);
    let program = program.ok_or_else(|| {
        ApiError::refused(format!(
            "{} is not ready to use on this computer",
            known.name
        ))
    })?;
    Ok(match known.id {
        "codex" => Start {
            program: node.map(|node| node.program).unwrap_or_default(),
            args: vec![bridge_folder(app).join(BRIDGE).join("dist/index.js").into()],
            env: vec![("CODEX_PATH", program.into())],
        },
        "gemini" => Start {
            program,
            args: vec!["--acp".into()],
            env: vec![],
        },
        _ => Start {
            program,
            args: vec!["acp".into()],
            env: vec![],
        },
    })
}

/// Installs the Codex bridge from the locked package, at the user's request.
pub(crate) async fn install(app: &App, path: &[PathBuf]) -> Result<(), ApiError> {
    let npm = find(path, "npm")
        .ok_or_else(|| ApiError::refused("npm was not found; install Node, then try again"))?;
    let folder = bridge_folder(app);
    let (package, lock) = app.bridge_manifest();
    let failed = |error: std::io::Error| {
        ApiError::refused(format!("cannot write {}: {error}", folder.display()))
    };
    // A half installed bridge must not look installed.
    match std::fs::remove_dir_all(&folder) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(failed(error)),
        _ => {}
    }
    std::fs::create_dir_all(&folder).map_err(failed)?;
    std::fs::write(folder.join("package.json"), package).map_err(failed)?;
    std::fs::write(folder.join("package-lock.json"), lock).map_err(failed)?;
    let mut command = tokio::process::Command::new(npm);
    command
        .args([
            "ci",
            "--omit=optional",
            "--ignore-scripts",
            "--no-audit",
            "--no-fund",
        ])
        .current_dir(&folder)
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .env("PATH", std::env::join_paths(path).unwrap_or_default());
    let done = tokio::time::timeout(INSTALL, command.output()).await;
    let why = match done {
        Ok(Ok(done)) if done.status.success() => return Ok(()),
        Ok(Ok(done)) => {
            let printed = String::from_utf8_lossy(&done.stderr).into_owned();
            let lines: Vec<&str> = printed.lines().filter(|line| !line.is_empty()).collect();
            lines[..lines.len().min(4)].join("\n")
        }
        Ok(Err(error)) => error.to_string(),
        Err(_) => "it took too long".into(),
    };
    let _ = std::fs::remove_dir_all(&folder);
    Err(ApiError::refused(format!(
        "the bridge could not be installed:\n{why}"
    )))
}

/// The package and lock to install from; tests put their own.
pub(crate) fn manifest() -> (String, String) {
    (PACKAGE.into(), LOCK.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_read_from_whatever_an_agent_prints() {
        assert_eq!(
            version_in("codex-cli 0.180.0\n").as_deref(),
            Some("0.180.0")
        );
        assert_eq!(version_in("v26.13.0").as_deref(), Some("26.13.0"));
        assert_eq!(version_in("1.18.9").as_deref(), Some("1.18.9"));
        assert_eq!(version_in("gemini, version unknown"), None);
        assert!(numbers("0.99.0") < numbers("0.166.0"));
    }

    #[test]
    fn the_lock_fixes_the_bridge_and_gives_every_package_a_checksum() {
        let lock: serde_json::Value = serde_json::from_str(LOCK).unwrap();
        let packages = lock["packages"].as_object().unwrap();
        assert_eq!(packages[BRIDGE]["version"], BRIDGE_VERSION);
        for (name, one) in packages.iter().filter(|(name, _)| !name.is_empty()) {
            assert!(one["integrity"].is_string(), "{name}");
            assert_eq!(one["hasInstallScript"], serde_json::Value::Null, "{name}");
        }
    }
}
