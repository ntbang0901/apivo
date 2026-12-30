//! `install`: from a few questions to a server that starts by itself and is ready for the team.

use std::{
    io::{ErrorKind, IsTerminal as _},
    net::{SocketAddr, TcpListener},
    path::{Path, PathBuf, absolute},
    time::{Duration, Instant},
};

use super::{
    Options,
    args::{InstallArgs, SetupArgs},
    folder, health, interview, quoted, read_password,
    service::{self, Machine, System},
    settings,
    setup::{self, recovery_words},
};
use crate::{
    config::{Config, FILE, TlsMode},
    door::error::Trouble,
    invite::Invite,
};

mod reach;

use reach::{CADDY, ask_internet, ask_network, ask_reach, found_here, reach_options};
pub use reach::{Reach, reach_named};

/// What the new server is made of: the flags, then the answers of the person at the terminal.
async fn asked_for(
    machine: &Machine,
    data: &Path,
    reach: Option<Reach>,
    asked: SetupArgs,
) -> Result<Options, Trouble> {
    let at_terminal = !asked.password_stdin && std::io::stdin().is_terminal();
    if !at_terminal && !asked.password_stdin {
        return Err(Trouble::invalid(
            "there is no terminal to ask on; pass --for, --login and --password-stdin",
        ));
    }
    if !at_terminal && asked.login.is_none() {
        return Err(Trouble::invalid("--password-stdin also needs --login"));
    }
    take_back(machine, data)?;
    setup::check_free(data)?;
    folder::check(data)?;
    let mut options = Options {
        data: data.to_owned(),
        login: asked.login.unwrap_or_default(),
        password: String::new(),
        name: asked.name,
        team: asked.team,
        listen: asked.listen,
        address: asked.address,
        tls: asked.tls,
        certificate: asked.certificate,
        key: asked.key,
        trusted_proxies: asked.trusted_proxy,
    };
    // A `server.yaml` already written by hand says where to listen.
    if !data.join(FILE).exists() {
        let reach = match reach {
            Some(reach) => reach,
            None if at_terminal => ask_reach().await?,
            None => return Err(Trouble::invalid("pass --for me, lan or internet")),
        };
        let found = found_here(machine);
        let mut public_accepted = false;
        if at_terminal {
            match reach {
                Reach::Me => {}
                Reach::Lan => public_accepted = ask_network(&mut options, &found).await?,
                Reach::Internet => ask_internet(&mut options).await?,
            }
        }
        reach_options(reach, &mut options, &found, public_accepted)?;
        settings::of(&options)?;
    }
    if at_terminal {
        interview::account(&mut options).await?;
    } else {
        options.password = read_password()?;
    }
    Ok(options)
}

/// A folder made for the service before there was an owner is the service's, and `setup` refuses
/// to write into another user's folder.
fn take_back(machine: &Machine, data: &Path) -> Result<(), Trouble> {
    #[cfg(unix)]
    if let (System::Linux { .. }, Ok(found)) = (machine.system, std::fs::metadata(data)) {
        use std::os::unix::fs::MetadataExt as _;
        let theirs = (machine.run)("id", &["-u", service::USER])
            .is_ok_and(|uid| uid.trim() == found.uid().to_string());
        if theirs && found.uid() != machine.uid {
            service::give(data, (machine.uid, machine.uid))?;
        }
    }
    let _ = (machine, data);
    Ok(())
}

/// Refuses, before any question, a machine where the service cannot be added. `again` is what was
/// typed, to be run another way.
fn check_machine(machine: &Machine, data: &Path, again: &str) -> Result<(), Trouble> {
    if super::compose_service().is_some() {
        return Err(Trouble::invalid(format!(
            "this server runs in a container, which Docker keeps running; there is nothing to \
             install. Set it up with: {}\nThen start it with: {}",
            super::typed_once(data, "setup"),
            super::run_command(data)
        )));
    }
    match machine.system {
        System::Other => Err(Trouble::invalid(
            "install adds a service on Linux and macOS; here, run setup once and then serve",
        )),
        System::Linux { systemd: false } => Err(Trouble::invalid(format!(
            "this machine does not run systemd, so no service can be added. Run these instead, and \
             stop the server with Ctrl-C:\n  {}\n  {}",
            super::typed_here(data, "setup"),
            super::typed_here(data, "serve")
        ))),
        System::Linux { .. } if machine.uid != 0 => Err(Trouble::invalid(format!(
            "install needs root to add a system service. Run:\n  sudo {again}"
        ))),
        System::Linux { .. } => {
            // `ProtectHome` and `PrivateTmp` hide these from the service.
            let hidden = ["/home", "/root", "/run/user", "/tmp", "/var/tmp"];
            match hidden.iter().find(|folder| data.starts_with(folder)) {
                Some(folder) => Err(Trouble::invalid(format!(
                    "the service cannot reach folders under {folder}; leave --data out to use \
                     /var/lib/apivo"
                ))),
                None => Ok(()),
            }
        }
        System::Mac if machine.uid == 0 => Err(Trouble::invalid(
            "on macOS the server runs as you: run install again without sudo",
        )),
        System::Mac => Ok(()),
    }
}

pub async fn from_command(data: PathBuf, asked: InstallArgs) -> Result<String, Trouble> {
    let machine = Machine::this()?;
    let data = absolute(data)?;
    let again: Vec<String> = std::iter::once(machine.exe.display().to_string())
        .chain(
            std::env::args_os()
                .skip(1)
                .map(|word| word.to_string_lossy().into_owned()),
        )
        .map(|word| quoted(&word))
        .collect();
    let name = service_name(&asked.service)?;
    check_machine(&machine, &data, &again.join(" "))?;
    let options = match super::is_set_up(&data)? {
        true => None,
        false => Some(asked_for(&machine, &data, asked.reach, asked.setup).await?),
    };
    install(&machine, &data, name, options).await
}

/// The name ends up in file names and in commands.
fn service_name(name: &str) -> Result<&str, Trouble> {
    let fine = |c: char| c.is_ascii_alphanumeric() || "-_".contains(c);
    match !name.is_empty() && name.len() <= 64 && name.chars().all(fine) {
        true => Ok(name),
        false => Err(Trouble::invalid(
            "a service name has letters, digits, - and _ only",
        )),
    }
}

/// Sets the server up when `options` are given, then puts the program and its service in place and
/// waits for it to answer. Safe to run again: the data stays, the program and service are renewed.
async fn install(
    machine: &Machine,
    data: &Path,
    name: &str,
    options: Option<Options>,
) -> Result<String, Trouble> {
    let is_new = options.is_some();
    if let Some(options) = options {
        let made = setup::setup(options).await?;
        // Now, not at the end: a later step can fail, and this is shown nowhere else.
        super::say(&recovery_words(&made.recovery));
    }
    let config = Config::load(data)?;
    if !service::is_running(machine, name) {
        check_port(config.listen)?;
    }
    service::stop(machine, name);
    place(machine, data, name, &config)?;
    service::start(machine, name).await?;
    wait(machine, data, name).await?;
    report(machine, data, name, &config, is_new)
}

/// Something else on the port would answer in the new server's place.
fn check_port(listen: SocketAddr) -> Result<(), Trouble> {
    match TcpListener::bind(listen) {
        Ok(_) => Ok(()),
        Err(error) if error.kind() == ErrorKind::AddrInUse => Err(Trouble::conflict(&format!(
            "something else already listens on {listen}; stop it, or change listen in server.yaml, \
             then run install again"
        ))),
        Err(error) => Err(Trouble::conflict(&format!(
            "cannot listen on {listen}: {error}; change listen in server.yaml, then run install again"
        ))),
    }
}

fn place(machine: &Machine, data: &Path, name: &str, config: &Config) -> Result<(), Trouble> {
    let placed = service::placed(machine, name);
    let failed = |path: &Path| {
        let path = path.display().to_string();
        move |error| Trouble::invalid(format!("could not write {path}: {error}"))
    };
    service::copy_program(&machine.exe, &placed.binary).map_err(failed(&placed.binary))?;
    let binary = placed.binary.display().to_string();
    let data_text = data.display().to_string();
    let definition = match machine.system {
        System::Mac => {
            let logs = machine.home.join("Library/Logs");
            std::fs::create_dir_all(&logs).map_err(failed(&logs))?;
            service::plist(
                &service::label(name),
                &binary,
                &data_text,
                &logs.join(format!("{name}.log")).display().to_string(),
            )
        }
        _ => {
            let user = service::service_user(machine)?;
            let mut writable = vec![];
            let backups = config.backups_in(data);
            if !backups.starts_with(data) {
                if !backups.exists() {
                    std::fs::create_dir_all(&backups).map_err(failed(&backups))?;
                    service::give(&backups, user).map_err(failed(&backups))?;
                }
                writable.push(backups.display().to_string());
            }
            service::give(data, user).map_err(failed(data))?;
            service::unit(&service::Unit {
                exe: &binary,
                data: &data_text,
                writable,
                low_port: config.listen.port() < 1024,
            })
        }
    };
    service::write_definition(&placed.definition, &definition).map_err(failed(&placed.definition))
}

async fn wait(machine: &Machine, data: &Path, name: &str) -> Result<(), Trouble> {
    let started = Instant::now();
    loop {
        let answer = health::health(data).await;
        if answer.is_ok() && service::is_running(machine, name) {
            return Ok(());
        }
        if started.elapsed() >= machine.patience {
            let look = match machine.system {
                System::Mac => format!(
                    "{} and {}",
                    machine
                        .home
                        .join("Library/Logs")
                        .join(format!("{name}.log"))
                        .display(),
                    super::typed_here(data, "logs")
                ),
                _ => format!("journalctl -u {name} -n 50"),
            };
            return Err(Trouble::conflict(&format!(
                "the service is installed, but the server did not answer within {} seconds. See \
                 why with: {look}\nThen run install again",
                machine.patience.as_secs()
            )));
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

fn report(
    machine: &Machine,
    data: &Path,
    name: &str,
    config: &Config,
    is_new: bool,
) -> Result<String, Trouble> {
    let invite = Invite::of(data, config)?;
    let mac = machine.system == System::Mac;
    let command = |rest: &str| match mac {
        true => {
            let program = service::placed(machine, name).binary;
            let typed = super::typed_here(data, rest);
            typed.replacen("apivo-server", &quoted(&program.display().to_string()), 1)
        }
        false => format!(
            "sudo -u {} {}",
            service::USER,
            super::typed_here(data, rest)
        ),
    };
    let mut text = format!(
        "\napivo-server is running and starts by itself.\n\nAddress: {}\n",
        config.address()
    );
    if let Some(pin) = &invite.fingerprint {
        text += &format!("Certificate fingerprint: {pin}\n");
    }
    text += &format!("Invite link: {}\n", invite.link);
    text += "\nNext: open apivo, choose \"Sync with a server…\" and paste the invite link.\n";
    if config.tls == TlsMode::Proxy {
        text += &format!(
            "Your reverse proxy passes requests to {}. For Caddy, with your domain:\n\n{}\n",
            config.listen,
            CADDY.replace("127.0.0.1:8443", &config.listen.to_string())
        );
    }
    if !config.listen.ip().is_loopback() {
        text += &format!(
            "If others cannot reach it, let TCP port {} through the firewall of this machine; \
             apivo-server does not change the firewall.\n",
            config.listen.port()
        );
    }
    if mac {
        text += "It runs only while you are logged in to this Mac.\n";
    }
    if !is_new {
        text += &format!(
            "The data and server.yaml were left as they were. Lost the recovery code? {} makes a new \
             one for the backups made from then on.\n",
            command("recovery-code")
        );
    }
    let remove = match mac {
        true => format!(
            "launchctl bootout gui/{}/{}",
            machine.uid,
            service::label(name)
        ),
        false => format!("sudo systemctl disable --now {name}"),
    };
    text += &format!(
        "\nCheck on it: {}\nLook for trouble: {}\nAdd each teammate: {}\nStop it: {remove}",
        command("status"),
        command("doctor"),
        command("member add <NAME>"),
    );
    Ok(text)
}

#[cfg(all(test, unix))]
mod tests;
