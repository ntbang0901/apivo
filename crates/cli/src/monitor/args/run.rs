//! Cờ của những lệnh làm monitor chạy: ngay bây giờ, theo giờ, hay cả khi app đã đóng.

use std::time::Duration;

use clap::{Args, Subcommand};

use super::OneArgs;
use super::limit;
use crate::args::HELP;

#[derive(Args, Debug)]
pub struct RunNowArgs {
    #[command(flatten)]
    pub one: OneArgs,
    /// Bắt đầu rồi thoát ngay, xem kết quả sau bằng "monitor runs"
    #[arg(
        long = "async",
        conflicts_with = "suppress_exit_code",
        help_heading = "Chạy"
    )]
    pub detached: bool,
    /// Giới hạn cho lượt này, từ 1s tới 1h
    #[arg(long, value_name = "THỜI GIAN", value_parser = limit, help_heading = "Chạy")]
    pub timeout: Option<Duration>,
    /// Luôn thoát với mã 0 khi đã chạy
    #[arg(short = 'x', long, help_heading = "Chạy")]
    pub suppress_exit_code: bool,
}

#[derive(Args, Debug)]
pub struct WatchArgs {
    /// Chạy cả những monitor có lịch mà chưa bật trên máy này
    #[arg(long, help_heading = "Chạy")]
    pub all: bool,
}

#[derive(Subcommand, Debug)]
pub enum BackgroundCommand {
    /// Để hệ điều hành gọi s1post mỗi phút
    #[command(help_template = HELP, override_usage = "s1post monitor background on [TÙY CHỌN]")]
    On(ReportArgs),
    /// Thôi chạy nền
    #[command(help_template = HELP, override_usage = "s1post monitor background off [TÙY CHỌN]")]
    Off(ReportArgs),
    /// Đang bật hay tắt, và hệ điều hành có đang gọi không
    #[command(help_template = HELP, override_usage = "s1post monitor background status [TÙY CHỌN]")]
    Status(ReportArgs),
}

#[derive(Args, Debug)]
pub struct ReportArgs {
    /// In ra JSON
    #[arg(long, help_heading = "In kết quả")]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct TickArgs {
    /// Giờ được coi là bây giờ, tính bằng mili giây, cho test
    #[arg(long, hide = true)]
    pub at: Option<i64>,
}
