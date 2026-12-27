//! Chuẩn bị một thư mục trống thành server có chủ. Vì `serve` không mở cổng khi chưa có chủ, không có
//! lúc nào người lạ vào trước thành chủ.

use std::{
    net::{IpAddr, SocketAddr},
    path::{Path, PathBuf},
};

use rusqlite::params;
use s1post_local::{FileKey, KeySource};

use super::{args::SetupArgs, read_password};
use crate::{
    account::{self, NewAccount, login, password},
    audit,
    clock::Clock,
    config::{self, Config, TlsMode},
    data::{Store, open},
    door::error::Trouble,
    random, tls,
};

#[derive(Default)]
pub struct Options {
    pub data: PathBuf,
    pub login: String,
    pub password: String,
    pub name: Option<String>,
    pub team: Option<String>,
    pub listen: Option<SocketAddr>,
    pub address: Option<String>,
    pub tls: Option<TlsMode>,
    pub certificate: Option<PathBuf>,
    pub key: Option<PathBuf>,
    pub trusted_proxies: Vec<IpAddr>,
}

/// Những gì người dựng server cần chép cho người khác.
#[derive(Debug)]
pub struct Made {
    pub address: String,
    pub listen: SocketAddr,
    /// Trống khi TLS do proxy lo.
    pub fingerprint: Option<String>,
    pub invite: String,
    pub account: String,
    pub team: String,
}

/// Đã có chủ chưa.
pub fn is_set_up(data: &Path) -> bool {
    let path = data.join(open::SERVER_DB);
    path.exists()
        && open::connect(&path, false)
            .and_then(|db| {
                Ok(db.query_row("SELECT count(*) FROM account", [], |r| r.get::<_, i64>(0))?)
            })
            .is_ok_and(|accounts| accounts > 0)
}

pub async fn setup(options: Options) -> Result<Made, Trouble> {
    let data = options.data.clone();
    if is_set_up(&data) {
        return Err(Trouble::conflict(
            "thư mục này đã có dữ liệu của một server, không chuẩn bị đè lên",
        ));
    }
    let login = account::normal_login(&options.login);
    if login.is_empty() || login.chars().count() > 100 {
        return Err(Trouble::invalid("tên đăng nhập dài từ 1 tới 100 ký tự"));
    }
    password::check_policy("password", &options.password, &login)?;
    let config = config_of(&options)?;
    open::private_dir(&data)?;
    write_config(&options, &data)?;
    FileKey(data.join("key"))
        .key()
        .map_err(|error| Trouble::Internal(error.to_string()))?;
    let certificate = match config.tls {
        TlsMode::Proxy => None,
        TlsMode::Files => config.certificate.clone(),
        TlsMode::SelfSigned => {
            tls::ensure_own(&data)?;
            Some(tls::own_files(&data).0)
        }
    };
    let fingerprint = certificate.as_deref().map(tls::fingerprint).transpose()?;
    let phc = password::hash(options.password).await?;
    let store = Store::open(&data, Clock::default(), Box::new(|_| {}))?;
    let team = random::hex_id::<12>()?;
    let team_name = options.team.unwrap_or_else(|| "Nhóm".into());
    let name = options.name.unwrap_or_else(|| options.login.trim().into());
    let made_team = team.clone();
    // Tài khoản ghi sau cùng, trong một giao dịch: đứt giữa chừng thì chạy lại được.
    let account = store
        .writer
        .run(move |tx| {
            tx.db.execute(
                "INSERT INTO team (id, name) VALUES (?1, ?2)",
                params![made_team, team_name],
            )?;
            let new = NewAccount {
                kind: "person",
                team: Some(&made_team),
                login: Some(&login),
                name: &name,
            };
            let id = account::create(tx.db, tx.now, &new)?;
            login::set_password(tx.db, tx.now, &id, &phc, None)?;
            tx.db.execute(
                "INSERT INTO role_grant (holder, scope, role, owner, at)
                 VALUES (?1, 'server', 'superAdmin', ?1, ?2)",
                params![id, tx.now],
            )?;
            audit::write(
                tx.db,
                tx.now,
                &audit::Entry {
                    team: Some(&made_team),
                    actor: Some(&id),
                    act: "server.setup",
                    place: "server",
                    ..audit::Entry::default()
                },
            )?;
            Ok(id)
        })
        .await?;
    let address = config.address();
    let invite = match (config.tls, &fingerprint) {
        // Chứng chỉ có chuỗi tin được thì app kiểm như mọi trang HTTPS.
        (TlsMode::SelfSigned, Some(pin)) => format!("s1post://server?at={address}&cert={pin}"),
        _ => format!("s1post://server?at={address}"),
    };
    Ok(Made {
        listen: config.listen,
        address,
        fingerprint,
        invite,
        account,
        team,
    })
}

fn flags_given(options: &Options) -> bool {
    options.listen.is_some()
        || options.address.is_some()
        || options.tls.is_some()
        || options.certificate.is_some()
        || options.key.is_some()
        || !options.trusted_proxies.is_empty()
}

fn config_of(options: &Options) -> Result<Config, Trouble> {
    if options.data.join(config::FILE).exists() {
        if flags_given(options) {
            return Err(Trouble::invalid(
                "đã có server.yaml trong thư mục: sửa file đó, hoặc xóa nó rồi chạy lại với các cờ",
            ));
        }
        return Config::load(&options.data);
    }
    let defaults = Config::default();
    let config = Config {
        listen: options.listen.unwrap_or(defaults.listen),
        address: options.address.clone(),
        tls: options.tls.unwrap_or_default(),
        certificate: options.certificate.clone(),
        key: options.key.clone(),
        trusted_proxies: options.trusted_proxies.clone(),
        ..defaults
    };
    config.check()?;
    if config.address.is_none() && config.listen.ip().is_unspecified() {
        return Err(Trouble::invalid(
            "nghe ở mọi địa chỉ thì phải ghi thêm --address, là địa chỉ người khác dùng để vào",
        ));
    }
    Ok(config)
}

/// Chỉ ghi những gì người dùng đã chọn, phần còn lại là mặc định ghi sẵn thành chú thích.
fn write_config(options: &Options, data: &Path) -> Result<(), Trouble> {
    let path = data.join(config::FILE);
    if path.exists() {
        return Ok(());
    }
    // Chuỗi JSON cũng là chuỗi YAML hợp lệ.
    let quoted = |text: &str| serde_json::Value::from(text).to_string();
    let mut text = String::from(
        "# Cấu hình của s1post-server. Sửa xong thì chạy lại server.\n\
         # Mặc định: listen 127.0.0.1:8443, tls self,\n\
         # keep { history: 90, audit: 180 }, session { idleDays: 30, maxDays: 180 },\n\
         # limits { push: 8MB, blob: 100MB }\n",
    );
    if let Some(listen) = options.listen {
        text += &format!("listen: {}\n", quoted(&listen.to_string()));
    }
    if let Some(address) = &options.address {
        text += &format!("address: {}\n", quoted(address));
    }
    if let Some(mode) = options.tls {
        let mode = match mode {
            TlsMode::SelfSigned => "self",
            TlsMode::Files => "files",
            TlsMode::Proxy => "proxy",
        };
        text += &format!("tls: {mode}\n");
    }
    for (name, file) in [("certificate", &options.certificate), ("key", &options.key)] {
        if let Some(file) = file {
            text += &format!("{name}: {}\n", quoted(&file.display().to_string()));
        }
    }
    if !options.trusted_proxies.is_empty() {
        let list: Vec<String> = options
            .trusted_proxies
            .iter()
            .map(|ip| quoted(&ip.to_string()))
            .collect();
        text += &format!("trustedProxies: [{}]\n", list.join(", "));
    }
    Ok(open::private_file(&path, text.as_bytes())?)
}

pub async fn from_command(data: PathBuf, asked: SetupArgs) -> Result<String, Trouble> {
    let options = Options {
        data: data.clone(),
        login: asked.login,
        password: read_password()?,
        name: asked.name,
        team: asked.team,
        listen: asked.listen,
        address: asked.address,
        tls: asked.tls,
        certificate: asked.certificate,
        key: asked.key,
        trusted_proxies: asked.trusted_proxy,
    };
    let made = setup(options).await?;
    let mut text = format!(
        "Đã chuẩn bị xong ở {}.\n\nĐịa chỉ: {}\n",
        data.display(),
        made.address
    );
    if let Some(pin) = &made.fingerprint {
        text += &format!("Vân tay chứng chỉ: {pin}\n");
    }
    text += &format!("Link mời: {}\n", made.invite);
    if made.listen.ip().is_loopback() {
        text += "\nServer chỉ nghe trên máy này. Muốn máy khác vào được, sửa listen và address trong server.yaml.\n";
    }
    text += "\nChạy server bằng: s1post-server serve";
    Ok(text)
}
