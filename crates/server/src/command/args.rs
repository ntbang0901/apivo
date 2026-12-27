use std::{net::SocketAddr, path::PathBuf};

use clap::{ArgAction, Args, Parser, Subcommand};

use crate::{config::TlsMode, door::error::Trouble};

const HELP: &str = "\
{about}

Cách dùng: {usage}

{all-args}{after-help}";

#[derive(Parser)]
#[command(
    name = "s1post-server",
    override_usage = "s1post-server <LỆNH> [TÙY CHỌN]",
    version,
    about = "Server tự dựng của s1post: giữ bản chung của cả nhóm",
    help_template = HELP,
    subcommand_help_heading = "Lệnh",
    subcommand_value_name = "LỆNH",
    disable_help_subcommand = true,
    disable_help_flag = true,
    disable_version_flag = true,
    arg_required_else_help = true
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,

    /// Thư mục dữ liệu. Không ghi thì lấy biến S1POST_SERVER_DATA, rồi chỗ mặc định của máy
    #[arg(long, global = true, value_name = "THƯ MỤC", help_heading = "Khác")]
    pub data: Option<PathBuf>,
    /// In trợ giúp
    #[arg(short = 'h', long, global = true, action = ArgAction::Help, help_heading = "Khác")]
    help: Option<bool>,
    /// In số phiên bản
    #[arg(short = 'V', long, action = ArgAction::Version, help_heading = "Khác")]
    version: Option<bool>,
}

#[derive(Subcommand)]
pub enum Command {
    /// Chuẩn bị một thư mục trống: cấu hình, chứng chỉ, tài khoản chủ server
    #[command(help_template = HELP, next_help_heading = "Tùy chọn", override_usage = "s1post-server setup --login <TÊN> --password-stdin [TÙY CHỌN]")]
    Setup(Box<SetupArgs>),
    /// Chạy server tới khi bấm Ctrl-C
    #[command(help_template = HELP, next_help_heading = "Tùy chọn", override_usage = "s1post-server serve [TÙY CHỌN]")]
    Serve,
    /// In mọi đường vào và khóa của từng đường
    #[command(help_template = HELP, next_help_heading = "Tùy chọn", override_usage = "s1post-server doors [TÙY CHỌN]")]
    Doors {
        /// In dạng JSON
        #[arg(long)]
        json: bool,
    },
    /// Đặt lại mật khẩu cho một tài khoản
    #[command(help_template = HELP, next_help_heading = "Tùy chọn", override_usage = "s1post-server reset-password <TÊN> [TÙY CHỌN]")]
    ResetPassword {
        /// Tên đăng nhập
        #[arg(value_name = "TÊN", help_heading = "Tham số")]
        login: String,
        /// Đặt thẳng mật khẩu đọc từ stdin, thay vì in link dùng một lần
        #[arg(long)]
        password_stdin: bool,
    },
}

#[derive(Args)]
pub struct SetupArgs {
    /// Tên đăng nhập của chủ server
    #[arg(long, value_name = "TÊN")]
    pub login: String,
    /// Đọc mật khẩu từ stdin, để nó không nằm trong lịch sử lệnh
    #[arg(long, required = true)]
    pub password_stdin: bool,
    /// Tên hiện ra của chủ server
    #[arg(long, value_name = "TÊN")]
    pub name: Option<String>,
    /// Tên team đầu tiên
    #[arg(long, value_name = "TÊN")]
    pub team: Option<String>,
    /// Chỗ server nghe, mặc định 127.0.0.1:8443
    #[arg(long, value_name = "IP:CỔNG")]
    pub listen: Option<SocketAddr>,
    /// Địa chỉ người khác dùng để vào, ví dụ https://192.168.1.10:8443
    #[arg(long, value_name = "ĐỊA CHỈ")]
    pub address: Option<String>,
    /// self (chứng chỉ tự ký), files (chứng chỉ của bạn) hoặc proxy (sau Caddy, nginx)
    #[arg(long, value_name = "KIỂU", value_parser = tls_mode)]
    pub tls: Option<TlsMode>,
    /// File chứng chỉ, dùng với --tls files
    #[arg(long, value_name = "FILE")]
    pub certificate: Option<PathBuf>,
    /// File khóa riêng, dùng với --tls files
    #[arg(long, value_name = "FILE")]
    pub key: Option<PathBuf>,
    /// Địa chỉ của proxy được tin, dùng với --tls proxy; ghi nhiều lần nếu có nhiều proxy
    #[arg(long, value_name = "IP")]
    pub trusted_proxy: Vec<std::net::IpAddr>,
}

fn tls_mode(text: &str) -> Result<TlsMode, String> {
    match text {
        "self" => Ok(TlsMode::SelfSigned),
        "files" => Ok(TlsMode::Files),
        "proxy" => Ok(TlsMode::Proxy),
        _ => Err("chọn self, files hoặc proxy".into()),
    }
}

pub fn default_data() -> Result<PathBuf, Trouble> {
    if let Some(dir) = std::env::var_os("S1POST_SERVER_DATA").filter(|dir| !dir.is_empty()) {
        return Ok(dir.into());
    }
    if cfg!(target_os = "linux") {
        return Ok("/var/lib/s1post".into());
    }
    let (home, under) = if cfg!(target_os = "macos") {
        ("HOME", "Library/Application Support/s1post-server")
    } else {
        ("APPDATA", "s1post-server")
    };
    std::env::var_os(home)
        .map(|home| PathBuf::from(home).join(under))
        .ok_or_else(|| Trouble::invalid("không biết để dữ liệu ở đâu, chỉ ra bằng --data"))
}
