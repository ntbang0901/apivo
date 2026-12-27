//! Cờ của những lệnh đổi một monitor.

use std::time::Duration;

use clap::{ArgGroup, Args};

use super::{OneArgs, limit};
use crate::args::duration;

/// Những gì đặt được cho một monitor.
#[derive(Args, Debug, Default, PartialEq)]
#[command(next_help_heading = "Monitor")]
pub struct Settings {
    /// Collection monitor chạy
    #[arg(long, value_name = "TÊN")]
    pub collection: Option<String>,
    /// Chỉ chạy folder hay request này. Dùng nhiều lần thì chạy theo đúng thứ tự đã ghi, và request
    /// thêm sau này không tự chạy
    #[arg(short = 'i', long, value_name = "TÊN")]
    pub item: Vec<String>,
    /// Tên monitor. Mặc định là tên của thứ được chạy
    #[arg(long, value_name = "TÊN")]
    pub name: Option<String>,
    /// Environment dùng khi chạy. Không nói thì không dùng environment nào
    #[arg(short = 'e', long, value_name = "TÊN")]
    pub environment: Option<String>,
    /// Năm ô kiểu cron, "" là chỉ chạy khi được gọi
    #[arg(long, value_name = "CRON")]
    pub schedule: Option<String>,
    /// Ví dụ Asia/Ho_Chi_Minh. Mặc định là múi giờ của máy tạo monitor
    #[arg(long, value_name = "TÊN")]
    pub timezone: Option<String>,
    /// File CSV hoặc JSON, mỗi vòng lặp dùng một dòng. "" là thôi dùng
    #[arg(short = 'd', long = "iteration-data", value_name = "FILE")]
    pub data: Option<String>,
    /// Số vòng lặp
    #[arg(short = 'n', long = "iteration-count", value_name = "SỐ", value_parser = clap::value_parser!(u32).range(1..))]
    pub iterations: Option<u32>,
    /// Số lần gửi lại một request bị hỏng
    #[arg(long, value_name = "SỐ", value_parser = clap::value_parser!(u32).range(..=10))]
    pub retry: Option<u32>,
    /// Giới hạn cho cả lượt chạy, từ 1s tới 1h, ví dụ 30s. Mặc định là 10 phút
    #[arg(long, value_name = "THỜI GIAN", value_parser = limit)]
    pub timeout: Option<Duration>,
    /// Nghỉ giữa hai request
    #[arg(long, value_name = "THỜI GIAN", value_parser = duration)]
    pub delay: Option<Duration>,
    /// Không kiểm tra chứng chỉ của server; "--insecure false" là theo cài đặt của app
    #[arg(long, value_name = "true|false", num_args = 0..=1, default_missing_value = "true", hide_possible_values = true)]
    pub insecure: Option<bool>,
    /// Không theo chuyển hướng; "--block-redirects false" là theo cài đặt của app
    #[arg(long, value_name = "true|false", num_args = 0..=1, default_missing_value = "true", hide_possible_values = true)]
    pub block_redirects: Option<bool>,
}

#[derive(Args, Debug)]
pub struct CreateArgs {
    #[command(flatten)]
    pub settings: Settings,
    /// Tạo xong không chạy thử
    #[arg(long)]
    pub no_run_now: bool,
    /// Chưa chạy theo lịch trên máy này
    #[arg(long)]
    pub disabled: bool,
    /// In ra JSON
    #[arg(long, help_heading = "In kết quả")]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct UpdateArgs {
    #[command(flatten)]
    pub one: OneArgs,
    #[command(flatten)]
    pub settings: Settings,
    /// Chạy lại cả collection, theo thứ tự trong cây
    #[arg(long, conflicts_with = "item", help_heading = "Monitor")]
    pub clear_items: bool,
    /// Chạy không dùng environment nào
    #[arg(long, conflicts_with = "environment", help_heading = "Monitor")]
    pub clear_environment: bool,
}

#[derive(Args, Debug)]
pub struct DeleteArgs {
    #[command(flatten)]
    pub one: OneArgs,
    /// Không hỏi lại
    #[arg(long, help_heading = "Xóa")]
    pub yes: bool,
}

#[derive(Args, Debug)]
#[command(group = ArgGroup::new("việc")
    .required(true)
    .args(["keep", "forget", "allow_scripts", "revoke_scripts"]))]
pub struct VaultArgs {
    #[command(flatten)]
    pub one: OneArgs,
    /// Giữ riêng cho monitor một bản của mục két này. Dùng nhiều lần cho nhiều mục, và thay cho lần
    /// giữ trước. Cần S1POST_VAULT_PASSWORD nếu két đang khóa
    #[arg(long, value_name = "TÊN", help_heading = "Két")]
    pub keep: Vec<String>,
    /// Xóa mọi bản đã giữ
    #[arg(long, help_heading = "Két")]
    pub forget: bool,
    /// Đọc các script monitor chạy có dùng két, rồi luôn cho phép chúng, như nút trong app
    #[arg(long, help_heading = "Két")]
    pub allow_scripts: bool,
    /// Thu lại quyền đọc két của script trong những collection monitor chạy
    #[arg(long, help_heading = "Két")]
    pub revoke_scripts: bool,
    /// Không hỏi lại
    #[arg(long, help_heading = "Két")]
    pub yes: bool,
}
