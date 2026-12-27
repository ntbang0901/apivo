use std::{path::PathBuf, time::Duration};

use clap::{Args, Subcommand};
use s1post_service::RUN_LIMITS;

use crate::args::{HELP, duration};

mod change;
mod list;
mod run;

pub use change::{CreateArgs, DeleteArgs, Settings, UpdateArgs, VaultArgs};
pub use list::{Column, Health, ListArgs, MetricsArgs, RunsArgs, RunsCommand, Sort, State};
pub use run::{BackgroundCommand, RunNowArgs, TickArgs, WatchArgs};

const EXIT_CODES: &str = "\
Mã thoát:
  0  Lượt chạy đạt
  1  Lượt chạy hỏng hoặc không chạy được
  2  Lệnh sai, hoặc không đọc được workspace hay monitor";

const SCHEDULE: &str = "\
Lịch là năm ô như cron: phút, giờ, ngày, tháng, thứ. Ví dụ \"*/15 * * * *\" là mỗi 15 phút,
\"0 8 * * mon-fri\" là 8 giờ sáng ngày thường. Bỏ trống là chỉ chạy khi được gọi.
Monitor chạy trên máy này nên máy phải đang thức; muốn chạy cả khi đã đóng app thì dùng
\"s1post monitor background on\".";

/// Giới hạn gõ vào phải là giới hạn lượt chạy thật sự dùng, không sửa ngầm.
fn limit(text: &str) -> Result<Duration, String> {
    let limit = duration(text)?;
    let millis = u32::try_from(limit.as_millis()).unwrap_or(u32::MAX);
    match millis == 0 || RUN_LIMITS.contains(&millis) {
        true => Ok(limit),
        false => Err("giới hạn của một lượt từ 1s tới 1h, 0 là mặc định 10 phút".into()),
    }
}

#[derive(Args, Debug)]
pub struct MonitorArgs {
    /// Thư mục của workspace. Không nói thì tìm từ thư mục đang đứng lên
    #[arg(
        long,
        global = true,
        value_name = "THƯ MỤC",
        help_heading = "Workspace"
    )]
    pub workspace: Vec<PathBuf>,
    #[command(subcommand)]
    pub command: MonitorCommand,
}

#[derive(Subcommand, Debug)]
pub enum MonitorCommand {
    /// Liệt kê monitor của workspace
    #[command(help_template = HELP, override_usage = "s1post monitor list [TÙY CHỌN]")]
    List(ListArgs),
    /// Xem cấu hình, lượt cuối, lượt tới và điều cần sửa
    #[command(help_template = HELP, override_usage = "s1post monitor get <MONITOR> [TÙY CHỌN]")]
    Get(OneArgs),
    /// Tạo monitor rồi chạy thử một lần
    #[command(help_template = HELP, override_usage = "s1post monitor create --collection <TÊN> [TÙY CHỌN]", after_help = SCHEDULE)]
    Create(Box<CreateArgs>),
    /// Sửa monitor
    #[command(help_template = HELP, override_usage = "s1post monitor update <MONITOR> [TÙY CHỌN]", after_help = SCHEDULE)]
    Update(Box<UpdateArgs>),
    /// Thôi chạy theo lịch trên máy này
    #[command(help_template = HELP, override_usage = "s1post monitor pause <MONITOR>")]
    Pause(OneArgs),
    /// Chạy theo lịch trên máy này
    #[command(help_template = HELP, override_usage = "s1post monitor resume <MONITOR>")]
    Resume(OneArgs),
    /// Xóa monitor, lấy lại được trong thời hạn của thùng rác
    #[command(help_template = HELP, override_usage = "s1post monitor delete <MONITOR> [TÙY CHỌN]")]
    Delete(DeleteArgs),
    /// Lấy lại monitor đã xóa
    #[command(help_template = HELP, override_usage = "s1post monitor restore <MONITOR>")]
    Restore(OneArgs),
    /// Cho monitor dùng két: giữ bản khi két khóa, cho phép script đọc
    #[command(help_template = HELP, override_usage = "s1post monitor vault <MONITOR> --keep <TÊN>... [TÙY CHỌN]\n       s1post monitor vault <MONITOR> --forget\n       s1post monitor vault <MONITOR> --allow-scripts [TÙY CHỌN]\n       s1post monitor vault <MONITOR> --revoke-scripts")]
    Vault(VaultArgs),
    /// Chạy ngay một lượt và đợi kết quả
    #[command(help_template = HELP, override_usage = "s1post monitor run <MONITOR> [TÙY CHỌN]", after_help = EXIT_CODES)]
    Run(RunNowArgs),
    /// Xem các lượt đã chạy
    #[command(help_template = HELP, override_usage = "s1post monitor runs <MONITOR> [TÙY CHỌN]\n       s1post monitor runs get <SỐ> [TÙY CHỌN]", args_conflicts_with_subcommands = true, subcommand_negates_reqs = true, subcommand_help_heading = "Lệnh")]
    Runs(RunsArgs),
    /// Thời gian chờ và số lượt hỏng
    #[command(help_template = HELP, override_usage = "s1post monitor metrics <MONITOR> [TÙY CHỌN]")]
    Metrics(MetricsArgs),
    /// Giữ lịch ở cửa sổ này cho tới khi bấm Ctrl-C, cho máy không mở app
    #[command(help_template = HELP, override_usage = "s1post monitor watch [TÙY CHỌN]")]
    Watch(WatchArgs),
    /// Chạy monitor cả khi app đã đóng
    #[command(help_template = HELP, override_usage = "s1post monitor background <on|off|status> [TÙY CHỌN]", subcommand_help_heading = "Lệnh", arg_required_else_help = true)]
    Background {
        #[command(subcommand)]
        command: BackgroundCommand,
    },
    /// Một lượt của đồng hồ, cho hệ điều hành gọi mỗi phút
    #[command(hide = true)]
    Tick(TickArgs),
}

#[derive(Args, Debug)]
pub struct OneArgs {
    /// Tên hoặc ID của monitor
    #[arg(value_name = "MONITOR", help_heading = "Đối số")]
    pub monitor: String,
    /// In ra JSON
    #[arg(long, help_heading = "In kết quả")]
    pub json: bool,
}
