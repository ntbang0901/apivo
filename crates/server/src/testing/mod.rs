//! Runs a real server in tests: HTTPS on 127.0.0.1, a temporary folder, a certificate made at run
//! time, a clock that can be pushed forward. Passwords and keys are all made at run time.

mod certificate;
mod client;
mod upkeep;

use std::{
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

use rusqlite::params;
use serde_json::json;

use crate::{
    Running, Surroundings,
    account::{self, NewAccount, NewCredential, login, password},
    clock::Clock,
    command::{self, Options},
    config::{Backups, Config},
    data::Tx,
    door::{
        error::Trouble,
        limit::{Pace, Rates},
    },
    log::Log,
    ops::disk::Disk,
    random, tls,
};

pub use certificate::Authority;
pub use client::{Client, Person, Reply};

/// The code an authenticator app holding `secret` shows at `now`.
pub fn two_factor_code(secret: &str, now: i64) -> String {
    crate::account::second_factor::code_at(secret, now).expect("a base32 secret")
}

/// The workspace every test server has.
pub const WORKSPACE: &str = "w-1";

pub struct TestServer {
    pub address: SocketAddr,
    /// `sha256:<hex>` of the certificate.
    pub pin: String,
    pub clock: Clock,
    pub team: String,
    /// The recovery code `setup` showed.
    pub recovery: String,
    /// What the server is told about free space; set before a restart.
    pub disk: Disk,
    /// The server owner, who created the workspace.
    pub owner: Person,
    dir: tempfile::TempDir,
    config: Config,
    limited: bool,
    running: Option<Running>,
    log: (Log, Arc<Mutex<Vec<String>>>),
}

/// A copy of the store, to simulate old data being copied over.
pub struct Backup {
    _dir: tempfile::TempDir,
    file: PathBuf,
}

fn unlimited() -> Rates {
    let pace = Pace {
        per_second: 1e9,
        burst: 1e9,
    };
    Rates::new(pace, pace)
}

impl TestServer {
    pub async fn start() -> Self {
        Self::start_with(|_| {}, false).await
    }

    /// `limited`: keeps the rate limits of a real server.
    pub async fn start_with(tune: impl FnOnce(&mut Config), limited: bool) -> Self {
        let dir = tempfile::tempdir().expect("temporary folder");
        let mut config = Config {
            listen: SocketAddr::from(([127, 0, 0, 1], 0)),
            // A backup made at every start would hold the lock the cleanup tests need.
            backup: Backups::off(),
            ..Config::default()
        };
        tune(&mut config);
        let owner_password = random::token("").expect("random number");
        let options = Options {
            data: dir.path().to_owned(),
            login: "an".into(),
            password: owner_password.clone(),
            name: Some("An".into()),
            listen: Some(config.listen),
            tls: (config.tls != Default::default()).then_some(config.tls),
            certificate: config.certificate.clone(),
            key: config.key.clone(),
            trusted_proxies: config.trusted_proxies.clone(),
            ..Options::default()
        };
        let made = command::setup(options).await.expect("setup");
        let mut server = Self {
            address: config.listen,
            pin: made.fingerprint.unwrap_or_default(),
            clock: Clock::default(),
            team: made.team,
            recovery: made.recovery,
            disk: Disk::default(),
            owner: Person::default(),
            dir,
            config,
            limited,
            running: None,
            log: Log::memory(),
        };
        server.up().await;
        let account = made.account;
        let token = server.session(&account).await;
        server.owner = server.person_of(account, "an", owner_password, token);
        let new = json!({ "name": "Shared", "id": WORKSPACE });
        let (status, body) = server.owner.call("POST", "/workspaces", new).await;
        assert_eq!(status, 200, "{body}");
        server
    }

    async fn up(&mut self) {
        let around = Surroundings {
            clock: self.clock.clone(),
            log: self.log.0.clone(),
            disk: self.disk.clone(),
            rates: if self.limited {
                Rates::default()
            } else {
                unlimited()
            },
        };
        let running = crate::start(self.dir.path(), self.config.clone(), around)
            .await
            .expect("open the server");
        // Reopening keeps the same port.
        self.address = running.address();
        self.config.listen = self.address;
        self.running = Some(running);
    }

    /// Shuts down gently, as on SIGTERM.
    pub async fn stop(&mut self) {
        if let Some(running) = self.running.take() {
            running.stop().await;
        }
    }

    pub async fn restart(&mut self) {
        self.stop().await;
        self.up().await;
    }

    pub fn copy(&self) -> Backup {
        let dir = tempfile::tempdir().expect("temporary folder");
        let file = dir.path().join("server.db");
        let db = rusqlite::Connection::open(self.data().join("server.db")).expect("open the store");
        db.execute("VACUUM INTO ?1", [file.to_str().expect("path")])
            .expect("copy the store");
        Backup { _dir: dir, file }
    }

    /// Copies an old store over and reopens.
    pub async fn put_back(&mut self, backup: Backup) {
        self.stop().await;
        for tail in ["-wal", "-shm"] {
            let _ = std::fs::remove_file(self.data().join(format!("server.db{tail}")));
        }
        std::fs::copy(&backup.file, self.data().join("server.db")).expect("copy over");
        self.up().await;
    }

    pub fn data(&self) -> &Path {
        self.dir.path()
    }

    /// Every log line so far.
    pub fn log(&self) -> Vec<String> {
        self.log
            .1
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn app(&self) -> &Arc<crate::App> {
        &self.running.as_ref().expect("the server is stopped").app
    }

    /// Writes straight to the store, for things this version has no route to create yet.
    pub async fn write<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Tx) -> Result<T, Trouble> + Send + 'static,
    ) -> T {
        self.app()
            .store
            .writer
            .run(work)
            .await
            .expect("write to the store")
    }

    fn client(&self) -> Client {
        Client::new(self.address, &self.pin)
    }

    fn person_of(&self, account: String, login: &str, password: String, token: String) -> Person {
        Person {
            account,
            login: login.into(),
            password,
            token,
            client: self.client(),
        }
    }

    /// A one-time code like the one the server owner hands to someone who forgot their password.
    pub async fn reset_code(&self, account: &str) -> String {
        let account = account.to_owned();
        self.write(move |tx| login::issue_reset(tx.db, tx.now, &account))
            .await
    }

    /// A stranger without a key.
    pub fn anonymous(&self) -> Person {
        self.person_of(String::new(), "", String::new(), String::new())
    }

    async fn session(&self, account: &str) -> String {
        let account = account.to_owned();
        self.write(move |tx| {
            let new = NewCredential {
                account: &account,
                kind: "session",
                name: "test machine",
                client: Some("app"),
                limits: "{}",
                expires_at: None,
            };
            Ok(account::issue(tx.db, tx.now, &new)?.token)
        })
        .await
    }

    /// A new person with role `role` on the default workspace; `None` is an unrelated person in no
    /// team. The key is a session that does not expire.
    pub async fn person(&self, name: &str, role: Option<&str>) -> Person {
        let password = random::token("").expect("random number");
        let phc = password::hash(password.clone()).await.expect("hash");
        let (login, role, team) = (
            account::normal_login(name),
            role.map(str::to_owned),
            self.team.clone(),
        );
        let (kept_login, kept_name) = (login.clone(), name.to_owned());
        let account = self
            .write(move |tx| {
                let new = NewAccount {
                    kind: "person",
                    team: role.is_some().then_some(team.as_str()),
                    login: Some(&login),
                    name: &kept_name,
                };
                let id = account::create(tx.db, tx.now, &new)?;
                login::set_password(tx.db, tx.now, &id, &phc, None)?;
                if let Some(role) = role {
                    tx.db.execute(
                        "INSERT INTO role_grant (holder, scope, place, role, owner, at)
                         VALUES (?1, 'workspace', ?2, ?3, ?1, ?4)",
                        params![id, WORKSPACE, role, tx.now],
                    )?;
                }
                Ok(id)
            })
            .await;
        let token = self.session(&account).await;
        self.person_of(account, &kept_login, password, token)
    }
}

/// Certificate of the test server, for tests that connect on their own.
pub fn fingerprint_of(data: &Path) -> String {
    tls::fingerprint(&tls::own_files(data).0).expect("read the certificate")
}
