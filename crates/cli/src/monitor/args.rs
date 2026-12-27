use std::{path::PathBuf, time::Duration};

use clap::{ArgGroup, Args, Subcommand, ValueEnum};

use crate::args::{HELP, at_least_one, duration};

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

#[derive(Args, Debug)]
pub struct DeleteArgs {
    #[command(flatten)]
    pub one: OneArgs,
    /// Không hỏi lại
    #[arg(long, help_heading = "Xóa")]
    pub yes: bool,
}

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
    /// Giới hạn cho cả lượt chạy, ví dụ 30s. Mặc định là 10 phút
    #[arg(long, value_name = "THỜI GIAN", value_parser = duration)]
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
    /// Giới hạn cho lượt này
    #[arg(long, value_name = "THỜI GIAN", value_parser = duration, help_heading = "Chạy")]
    pub timeout: Option<Duration>,
    /// Luôn thoát với mã 0 khi đã chạy
    #[arg(short = 'x', long, help_heading = "Chạy")]
    pub suppress_exit_code: bool,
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
