//! Dựng server thật trong test: HTTPS trên 127.0.0.1, thư mục tạm, chứng chỉ sinh lúc chạy, đồng hồ
//! đẩy tới được. Mật khẩu và khóa đều sinh lúc chạy.

use std::{
    net::SocketAddr,
    path::{Path, PathBuf},
    pin::Pin,
    sync::{Arc, Mutex, PoisonError},
};

use http_body_util::{BodyExt, Full};
use hyper_util::rt::TokioIo;
use openssl::{
    hash::MessageDigest,
    ssl::{SslConnector, SslMethod, SslVerifyMode},
};
use rusqlite::params;
use serde_json::{Value, json};
use tokio::net::TcpStream;
use tokio_openssl::SslStream;

use crate::{
    Running, Surroundings,
    account::{self, NewAccount, NewCredential, login, password},
    clock::Clock,
    command::{self, Options},
    config::Config,
    data::Tx,
    door::{
        error::Trouble,
        limit::{Pace, Rates},
    },
    log::Log,
    random, tls,
};

/// Workspace có sẵn của mọi server thử.
pub const WORKSPACE: &str = "w-1";

pub struct TestServer {
    pub address: SocketAddr,
    /// `sha256:<hex>` của chứng chỉ.
    pub pin: String,
    pub clock: Clock,
    pub team: String,
    /// Chủ server, người đã tạo workspace.
    pub owner: Person,
    dir: tempfile::TempDir,
    config: Config,
    limited: bool,
    running: Option<Running>,
    log: (Log, Arc<Mutex<Vec<String>>>),
}

/// Một bản chép của kho, để giả lập chép đè dữ liệu cũ.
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

    /// `limited`: giữ giới hạn lượt gọi như server thật.
    pub async fn start_with(tune: impl FnOnce(&mut Config), limited: bool) -> Self {
        let dir = tempfile::tempdir().expect("thư mục tạm");
        let mut config = Config {
            listen: SocketAddr::from(([127, 0, 0, 1], 0)),
            ..Config::default()
        };
        tune(&mut config);
        let owner_password = random::token("").expect("số ngẫu nhiên");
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
        let new = json!({ "name": "Chung", "id": WORKSPACE });
        let (status, body) = server.owner.call("POST", "/workspaces", new).await;
        assert_eq!(status, 200, "{body}");
        server
    }

    async fn up(&mut self) {
        let around = Surroundings {
            clock: self.clock.clone(),
            log: self.log.0.clone(),
            rates: if self.limited {
                Rates::default()
            } else {
                unlimited()
            },
        };
        let running = crate::start(self.dir.path(), self.config.clone(), around)
            .await
            .expect("mở server");
        // Mở lại thì vẫn đúng cổng cũ.
        self.address = running.address();
        self.config.listen = self.address;
        self.running = Some(running);
    }

    /// Tắt êm, như khi nhận SIGTERM.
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
        let dir = tempfile::tempdir().expect("thư mục tạm");
        let file = dir.path().join("server.db");
        let db = rusqlite::Connection::open(self.data().join("server.db")).expect("mở kho");
        db.execute("VACUUM INTO ?1", [file.to_str().expect("đường dẫn")])
            .expect("chép kho");
        Backup { _dir: dir, file }
    }

    /// Chép đè kho cũ rồi mở lại.
    pub async fn put_back(&mut self, backup: Backup) {
        self.stop().await;
        for tail in ["-wal", "-shm"] {
            let _ = std::fs::remove_file(self.data().join(format!("server.db{tail}")));
        }
        std::fs::copy(&backup.file, self.data().join("server.db")).expect("chép đè");
        self.up().await;
    }

    pub fn data(&self) -> &Path {
        self.dir.path()
    }

    /// Mọi dòng log tới lúc này.
    pub fn log(&self) -> Vec<String> {
        self.log
            .1
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn app(&self) -> &Arc<crate::App> {
        &self.running.as_ref().expect("server đang tắt").app
    }

    /// Ghi thẳng vào kho, cho những thứ bản này chưa có đường tạo.
    pub async fn write<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Tx) -> Result<T, Trouble> + Send + 'static,
    ) -> T {
        self.app().store.writer.run(work).await.expect("ghi kho")
    }

    fn client(&self) -> Client {
        Client {
            address: self.address,
            pin: self.pin.clone(),
        }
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

    /// Người lạ chưa có khóa.
    pub fn anonymous(&self) -> Person {
        self.person_of(String::new(), "", String::new(), String::new())
    }

    async fn session(&self, account: &str) -> String {
        let account = account.to_owned();
        self.write(move |tx| {
            let new = NewCredential {
                account: &account,
                kind: "session",
                name: "máy thử",
                client: Some("app"),
                limits: "{}",
                expires_at: None,
            };
            Ok(account::issue(tx.db, tx.now, &new)?.token)
        })
        .await
    }

    /// Người mới có vai trò `role` trên workspace mặc định; `None` là người không liên quan, không ở
    /// team nào. Khóa là một phiên không hết hạn.
    pub async fn person(&self, name: &str, role: Option<&str>) -> Person {
        let password = random::token("").expect("số ngẫu nhiên");
        let phc = password::hash(password.clone()).await.expect("băm");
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

/// Kết nối HTTPS nhận server bằng vân tay chứng chỉ.
#[derive(Clone)]
pub struct Client {
    address: SocketAddr,
    pin: String,
}

impl Default for Client {
    fn default() -> Self {
        Self {
            address: SocketAddr::from(([127, 0, 0, 1], 1)),
            pin: String::new(),
        }
    }
}

pub struct Reply {
    pub status: u16,
    pub headers: hyper::HeaderMap,
    pub body: Vec<u8>,
}

impl Reply {
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }
}

impl Client {
    pub fn new(address: SocketAddr, pin: &str) -> Self {
        Self {
            address,
            pin: pin.into(),
        }
    }

    pub async fn connect(&self) -> std::io::Result<SslStream<TcpStream>> {
        let other = |text: String| std::io::Error::other(text);
        let stream = TcpStream::connect(self.address).await?;
        let mut builder =
            SslConnector::builder(SslMethod::tls_client()).map_err(|e| other(e.to_string()))?;
        builder.set_verify(SslVerifyMode::NONE);
        let ssl = builder
            .build()
            .configure()
            .and_then(|config| config.verify_hostname(false).into_ssl("s1post"))
            .map_err(|e| other(e.to_string()))?;
        let mut stream = SslStream::new(ssl, stream).map_err(|e| other(e.to_string()))?;
        Pin::new(&mut stream)
            .connect()
            .await
            .map_err(|e| other(e.to_string()))?;
        let shown = stream
            .ssl()
            .peer_certificate()
            .and_then(|cert| cert.digest(MessageDigest::sha256()).ok())
            .map(|digest| format!("sha256:{}", random::hex(&digest)));
        if shown.as_deref() != Some(&self.pin) {
            return Err(other("vân tay chứng chỉ khác".into()));
        }
        Ok(stream)
    }

    /// Một lượt gọi trên một kết nối mới. `path` là đường đầy đủ.
    pub async fn send(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: Vec<u8>,
    ) -> std::io::Result<Reply> {
        let other = |e: hyper::Error| std::io::Error::other(e);
        let stream = self.connect().await?;
        let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
            .await
            .map_err(other)?;
        tokio::spawn(connection);
        let mut request = hyper::Request::builder()
            .method(method)
            .uri(path)
            .header("host", self.address.to_string());
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let request = request
            .body(Full::new(bytes::Bytes::from(body)))
            .map_err(std::io::Error::other)?;
        let response = sender.send_request(request).await.map_err(other)?;
        let status = response.status().as_u16();
        let headers = response.headers().clone();
        let body = response.into_body().collect().await.map_err(other)?;
        Ok(Reply {
            status,
            headers,
            body: body.to_bytes().to_vec(),
        })
    }
}

/// Một người gọi vào server.
#[derive(Clone, Default)]
pub struct Person {
    pub account: String,
    pub login: String,
    pub password: String,
    /// Trống là gọi không kèm khóa.
    pub token: String,
    pub client: Client,
}

impl Person {
    /// Cùng người, dùng khóa khác.
    pub fn with(&self, token: &str) -> Person {
        Person {
            token: token.into(),
            ..self.clone()
        }
    }

    /// `path` tính từ sau `/api/v1`.
    pub async fn call(&self, method: &str, path: &str, body: Value) -> (u16, Value) {
        let body = match body {
            Value::Null => vec![],
            body => body.to_string().into_bytes(),
        };
        let reply = self.send(method, &format!("/api/v1{path}"), body).await;
        (reply.status, reply.json())
    }

    pub async fn get(&self, path: &str) -> (u16, Value) {
        self.call("GET", path, Value::Null).await
    }

    /// Gọi với đường đầy đủ và thân thô.
    pub async fn send(&self, method: &str, path: &str, body: Vec<u8>) -> Reply {
        let bearer = format!("Bearer {}", self.token);
        let headers: &[(&str, &str)] = match self.token.is_empty() {
            true => &[],
            false => &[("authorization", &bearer)],
        };
        self.client
            .send(method, path, headers, body)
            .await
            .expect("gọi server")
    }
}

/// Chứng chỉ của server thử, cho test tự nối.
pub fn fingerprint_of(data: &Path) -> String {
    tls::fingerprint(&tls::own_files(data).0).expect("đọc chứng chỉ")
}
