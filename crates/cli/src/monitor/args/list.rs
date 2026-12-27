//! Cờ của những lệnh xem: danh sách, các lượt đã chạy và số liệu.

use clap::{Args, Subcommand, ValueEnum};

use super::OneArgs;
use crate::args::{HELP, at_least_one};

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum Health {
    Healthy,
    Unhealthy,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum State {
    Active,
    Paused,
    Removed,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum Sort {
    Name,
    Next,
}

#[derive(Args, Debug)]
#[command(next_help_heading = "Lọc")]
pub struct ListArgs {
    /// healthy (đạt), unhealthy (đang hỏng) hoặc unknown (chưa rõ)
    #[arg(long, value_name = "SỨC KHỎE", hide_possible_values = true)]
    pub health: Option<Health>,
    /// active (đang chạy theo lịch trên máy này), paused (tạm dừng) hoặc removed (đã xóa)
    #[arg(long, value_name = "TRẠNG THÁI", hide_possible_values = true)]
    pub state: Option<State>,
    /// Chỉ monitor chạy thứ nằm trong collection này
    #[arg(long, value_name = "TÊN")]
    pub collection: Option<String>,
    /// Chỉ monitor chạy bằng environment này
    #[arg(long, value_name = "TÊN")]
    pub environment: Option<String>,
    /// name (theo tên, mặc định) hoặc next (lượt tới sớm đứng trước)
    #[arg(
        long,
        value_name = "CÁCH",
        default_value = "name",
        hide_default_value = true,
        hide_possible_values = true
    )]
    pub sort: Sort,
    /// Số monitor nhiều nhất được liệt kê
    #[arg(long, value_name = "SỐ", value_parser = at_least_one)]
    pub limit: Option<u32>,
    /// Xem tiếp từ sau monitor có ID này, được ghi ở cuối trang trước
    #[arg(long, value_name = "ID")]
    pub cursor: Option<String>,
    /// Chỉ in những cột này, cách nhau bằng dấu phẩy: name, state, health, schedule, last, next,
    /// collection, environment, id
    #[arg(
        long,
        value_name = "CỘT",
        value_delimiter = ',',
        hide_possible_values = true,
        conflicts_with = "json",
        help_heading = "In kết quả"
    )]
    pub columns: Vec<Column>,
    /// Không in dòng tên cột
    #[arg(long, conflicts_with = "json", help_heading = "In kết quả")]
    pub no_headers: bool,
    /// In ra JSON
    #[arg(long, help_heading = "In kết quả")]
    pub json: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Column {
    Name,
    State,
    Health,
    Schedule,
    Last,
    Next,
    Collection,
    Environment,
    Id,
}

#[derive(Args, Debug)]
pub struct RunsArgs {
    #[command(subcommand)]
    pub command: Option<RunsCommand>,
    /// Tên hoặc ID của monitor
    #[arg(value_name = "MONITOR", required = true, help_heading = "Đối số")]
    pub monitor: Option<String>,
    /// Chỉ lượt có kết quả này, dùng được nhiều lần: passed, failed, error, timedOut, blocked, stopped,
    /// missed, offline, slept
    #[arg(long, value_name = "KẾT QUẢ", value_parser = ["passed", "failed", "error", "timedOut", "blocked", "stopped", "missed", "offline", "slept"], hide_possible_values = true, help_heading = "Lọc")]
    pub result: Vec<String>,
    /// Ai gọi: schedule (lịch), manual (bấm trong app) hoặc cli (dòng lệnh)
    #[arg(long, value_name = "AI", value_parser = ["schedule", "manual", "cli"], hide_possible_values = true, help_heading = "Lọc")]
    pub trigger: Option<String>,
    /// Từ lúc nào: 30m, 24h, 7d hoặc 2026-05-31
    #[arg(long, value_name = "LÚC", help_heading = "Lọc")]
    pub since: Option<String>,
    /// Số lượt nhiều nhất, mặc định 20
    #[arg(
        long,
        value_name = "SỐ",
        value_parser = at_least_one,
        default_value_t = 20,
        hide_default_value = true,
        help_heading = "Lọc"
    )]
    pub limit: u32,
    /// Xem những lượt cũ hơn số này, được ghi ở cuối trang trước
    #[arg(long, value_name = "SỐ", help_heading = "Lọc")]
    pub cursor: Option<i64>,
    /// Chỉ những lượt hỏng
    #[arg(long, conflicts_with = "result", help_heading = "Lọc")]
    pub failed_only: bool,
    /// In ra JSON
    #[arg(long, help_heading = "In kết quả")]
    pub json: bool,
}

#[derive(Subcommand, Debug)]
pub enum RunsCommand {
    /// Xem một lượt theo số ghi ở cột SỐ
    #[command(help_template = HELP, override_usage = "s1post monitor runs get <SỐ> [TÙY CHỌN]")]
    Get {
        /// Số của lượt
        #[arg(value_name = "SỐ", help_heading = "Đối số")]
        number: i64,
        /// Chỉ những request hỏng
        #[arg(long, help_heading = "Lọc")]
        failed_only: bool,
        /// In ra JSON
        #[arg(long, help_heading = "In kết quả")]
        json: bool,
    },
}

#[derive(Args, Debug)]
pub struct MetricsArgs {
    #[command(flatten)]
    pub one: OneArgs,
    /// Từ lúc nào: 24h, 30d hoặc 2026-05-31. Mặc định là 7 ngày trước
    #[arg(long, value_name = "LÚC", help_heading = "Lọc")]
    pub since: Option<String>,
    /// Tới lúc nào, mặc định là bây giờ
    #[arg(long, value_name = "LÚC", help_heading = "Lọc")]
    pub until: Option<String>,
    /// Số request nhiều nhất được liệt kê, mặc định 10
    #[arg(
        long,
        value_name = "SỐ",
        value_parser = at_least_one,
        default_value_t = 10,
        hide_default_value = true,
        help_heading = "Lọc"
    )]
    pub limit: u32,
}
