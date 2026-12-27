//! Cờ của `env` và `globals`.

use clap::{Args, Subcommand};

use super::HELP;

pub(super) const ENV_EXAMPLES: &str = "\
Ví dụ:
  s1post env list
  s1post env create Staging url=https://staging.example.com --extends Chung
  s1post env set Prod url=https://api.example.com
  echo \"$TOKEN\" | s1post env set Prod token --secret
  s1post env get Prod url";

pub(super) const GLOBALS_EXAMPLES: &str = "\
Ví dụ:
  s1post globals get
  s1post globals set version=2 region=vn
  s1post globals unset region";

#[derive(Subcommand, Debug)]
pub enum EnvCommand {
    /// Liệt kê environment
    #[command(help_template = HELP, override_usage = "s1post env list [TÙY CHỌN]")]
    List {
        /// Chỉ environment có tên chứa chữ này
        #[arg(short, long, value_name = "CHỮ", help_heading = "Lọc")]
        filter: Option<String>,
    },
    /// Xem một environment, hoặc giá trị một biến của nó
    #[command(help_template = HELP, override_usage = "s1post env get <ENV> [BIẾN]")]
    Get {
        /// Tên, ID hoặc file của environment
        #[arg(value_name = "ENV", help_heading = "Đối số")]
        env: String,
        /// Chỉ in giá trị của biến này
        #[arg(value_name = "BIẾN", help_heading = "Đối số")]
        name: Option<String>,
    },
    /// Tạo environment mới
    #[command(help_template = HELP, override_usage = "s1post env create <TÊN> [BIẾN=GIÁ TRỊ]... [TÙY CHỌN]")]
    Create {
        /// Tên phần tử mới
        #[arg(value_name = "TÊN", help_heading = "Đối số")]
        name: String,
        /// Biến đặt sẵn cho environment
        #[arg(value_name = "BIẾN=GIÁ TRỊ", help_heading = "Đối số")]
        values: Vec<String>,
        /// Lấy biến của environment này trước khi thêm biến của mình
        #[arg(long, value_name = "ENV", help_heading = "Environment")]
        extends: Option<String>,
        /// Ghi chú về environment
        #[arg(long, value_name = "CHỮ", help_heading = "Environment")]
        description: Option<String>,
        /// Màu nhận ra trong app, ví dụ red
        #[arg(long, value_name = "MÀU", help_heading = "Environment")]
        color: Option<String>,
        /// Đánh dấu là môi trường thật, app nhắc khi gửi
        #[arg(long, help_heading = "Environment")]
        careful: bool,
        /// Môi trường thật, hỏi lại trước khi gửi request có thể đổi dữ liệu
        #[arg(long, help_heading = "Environment")]
        confirm_changes: bool,
        /// Vẫn ghi vào file giá trị trông như bí mật, khi biết chắc nó không phải
        #[arg(long, help_heading = "Environment")]
        plain: bool,
        /// Đã có environment cùng tên thì thay nội dung của nó, giữ nguyên ID. Giá trị riêng và bí mật
        /// máy này giữ cho bản cũ cũng bỏ
        #[arg(long, help_heading = "Environment")]
        force: bool,
    },
    /// Đặt giá trị biến, thêm biến nếu chưa có
    #[command(help_template = HELP, override_usage = "s1post env set <ENV> <BIẾN=GIÁ TRỊ>... [TÙY CHỌN]", after_help = SET_EXAMPLES)]
    Set {
        /// Tên, ID hoặc file của environment
        #[arg(value_name = "ENV", help_heading = "Đối số")]
        env: String,
        #[command(flatten)]
        change: SetArgs,
    },
    /// Bỏ biến khỏi environment
    #[command(help_template = HELP, override_usage = "s1post env unset <ENV> <BIẾN>...")]
    Unset {
        /// Tên, ID hoặc file của environment
        #[arg(value_name = "ENV", help_heading = "Đối số")]
        env: String,
        /// Tên biến
        #[arg(value_name = "BIẾN", required = true, help_heading = "Đối số")]
        names: Vec<String>,
    },
    /// Xóa environment. File vào thùng rác của app
    #[command(help_template = HELP, override_usage = "s1post env delete <ENV> [--yes]")]
    Delete {
        /// Tên, ID hoặc file của environment
        #[arg(value_name = "ENV", help_heading = "Đối số")]
        env: String,
    },
}

impl EnvCommand {
    /// Có thể ghi vào workspace.
    pub fn edits(&self) -> bool {
        !matches!(self, Self::List { .. } | Self::Get { .. })
    }
}

#[derive(Subcommand, Debug)]
pub enum GlobalsCommand {
    /// Xem mọi biến toàn cục, hoặc giá trị một biến
    #[command(help_template = HELP, override_usage = "s1post globals get [BIẾN]", visible_alias = "list")]
    Get {
        /// Chỉ in giá trị của biến này
        #[arg(value_name = "BIẾN", help_heading = "Đối số")]
        name: Option<String>,
    },
    /// Đặt giá trị biến toàn cục, thêm biến nếu chưa có
    #[command(help_template = HELP, override_usage = "s1post globals set <BIẾN=GIÁ TRỊ>... [TÙY CHỌN]")]
    Set {
        #[command(flatten)]
        change: SetArgs,
    },
    /// Bỏ biến toàn cục
    #[command(help_template = HELP, override_usage = "s1post globals unset <BIẾN>...")]
    Unset {
        /// Tên biến
        #[arg(value_name = "BIẾN", required = true, help_heading = "Đối số")]
        names: Vec<String>,
    },
}

impl GlobalsCommand {
    /// Có thể ghi vào workspace.
    pub fn edits(&self) -> bool {
        !matches!(self, Self::Get { .. })
    }
}

#[derive(Args, Debug)]
pub struct SetArgs {
    /// Cặp BIẾN=GIÁ TRỊ. Với --secret và --vault chỉ ghi tên biến
    #[arg(value_name = "BIẾN=GIÁ TRỊ", required = true, help_heading = "Đối số")]
    pub values: Vec<String>,
    /// Biến bí mật: giá trị được hỏi ở terminal hoặc đọc từ stdin, cất vào kho của máy, không vào file
    #[arg(long, help_heading = "Biến", conflicts_with = "vault")]
    pub secret: bool,
    /// Biến bí mật lấy giá trị từ mục này trong két
    #[arg(long, value_name = "MỤC", help_heading = "Biến")]
    pub vault: Option<String>,
    /// Ghi chú cho biến
    #[arg(long, value_name = "CHỮ", help_heading = "Biến")]
    pub description: Option<String>,
    /// Tắt biến
    #[arg(long, help_heading = "Biến", conflicts_with = "enable")]
    pub disable: bool,
    /// Bật lại biến đang tắt
    #[arg(long, help_heading = "Biến")]
    pub enable: bool,
    /// Bỏ giá trị riêng mà máy này đang giữ, để giá trị vừa ghi có tác dụng
    #[arg(long, help_heading = "Biến")]
    pub forget_local: bool,
    /// Vẫn ghi vào file giá trị trông như bí mật, khi biết chắc nó không phải
    #[arg(long, help_heading = "Biến", conflicts_with_all = ["secret", "vault"])]
    pub plain: bool,
}

const SET_EXAMPLES: &str = "\
Ví dụ:
  s1post env set Prod url=https://api.example.com timeout=30
  echo \"$TOKEN\" | s1post env set Prod token --secret
  s1post env set Prod apiKey --vault khoa-that";
