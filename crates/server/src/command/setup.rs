//! Chuẩn bị một thư mục trống thành server có chủ. Vì `serve` không mở cổng khi chưa có chủ, không có
//! lúc nào người lạ vào trước thành chủ.

use std::{
    net::{IpAddr, SocketAddr},
    path::{PathBuf, absolute},
};

use rusqlite::params;
use s1post_local::{FileKey, KeySource};

use super::{
    args::SetupArgs,
    folder::{self, is_set_up},
    read_password, settings, typed,
};
use crate::{
    account::{self, NewAccount, login, password},
    audit,
    clock::Clock,
    config::TlsMode,
    data::{Store, open},
    door::error::Trouble,
    invite::Invite,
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
    /// Đứng sau proxy mà chưa khai proxy nào.
    pub proxy_unnamed: bool,
    /// Trống khi TLS do proxy lo.
    pub fingerprint: Option<String>,
    pub invite: String,
    pub account: String,
    pub team: String,
}

pub async fn setup(mut options: Options) -> Result<Made, Trouble> {
    let data = options.data.clone();
    if is_set_up(&data)? {
        return Err(Trouble::conflict(
            "thư mục này đã có dữ liệu của một server, không chuẩn bị đè lên",
        ));
    }
    let login = account::normal_login(&options.login);
    if login.is_empty() || login.chars().count() > 100 {
        return Err(Trouble::invalid("tên đăng nhập dài từ 1 tới 100 ký tự"));
    }
    password::check_policy("password", &options.password, &login)?;
    // `serve` thường chạy từ thư mục khác.
    for file in [&mut options.certificate, &mut options.key]
        .into_iter()
        .flatten()
    {
        *file = absolute(&*file)?;
    }
    let config = settings::of(&options)?;
    // Hỏng thì phải hỏng trước khi ghi gì, để sửa cờ rồi chạy lại được.
    folder::check(&data)?;
    if let (Some(certificate), Some(key)) = (&config.certificate, &config.key) {
        tls::check(certificate, key)?;
    }
    open::private_dir(&data)
        .map_err(|error| Trouble::invalid(format!("không tạo được {}: {error}", data.display())))?;
    settings::write(&options, &data)?;
    FileKey(data.join("key"))
        .key()
        .map_err(|error| Trouble::Internal(error.to_string()))?;
    if config.tls == TlsMode::SelfSigned {
        tls::ensure_own(&data)?;
    }
    let invite = Invite::of(&data, &config)?;
    let phc = password::hash(options.password).await?;
    let store = Store::open(&data, Clock::default(), Box::new(|_| {}))?;
    let team = random::hex_id::<12>()?;
    let team_name = written(options.team).unwrap_or_else(|| "Nhóm".into());
    let name = written(options.name).unwrap_or_else(|| options.login.trim().into());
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
    Ok(Made {
        address: config.address(),
        listen: config.listen,
        proxy_unnamed: config.tls == TlsMode::Proxy && config.trusted_proxies.is_empty(),
        fingerprint: invite.fingerprint,
        invite: invite.link,
        account,
        team,
    })
}

/// Bỏ khoảng trắng quanh tên, tên trống coi như không ghi.
fn written(name: Option<String>) -> Option<String> {
    name.map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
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
    if made.proxy_unnamed {
        text += &format!(
            "\nChưa khai proxy nên server thấy mọi người ở cùng một địa chỉ: một người thử sai mật khẩu nhiều lần thì cả \
             nhóm phải chờ. Cho proxy ghi header X-Forwarded-For rồi thêm vào server.yaml dòng\n\
             trustedProxies: [{}]\n",
            made.listen.ip()
        );
    } else if made.listen.ip().is_loopback() && made.fingerprint.is_some() {
        text += &format!(
            "\nServer chỉ nghe trên máy này. Muốn máy khác vào được, sửa listen và address trong server.yaml, \
                 rồi lấy link mời mới bằng: {}\n",
            typed(&data, "doors")
        );
    }
    text += &format!("\nChạy server bằng: {}", typed(&data, "serve"));
    Ok(text)
}
