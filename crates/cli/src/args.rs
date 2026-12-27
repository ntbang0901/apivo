mod dataset;
mod exchange;
mod items;
mod manage;
mod mock;
mod space;
mod values;
mod variables;

pub use exchange::*;
pub use items::*;
pub use manage::*;
pub use space::*;
pub use variables::*;

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    time::Duration,
};

use clap::{ArgAction, Args, Parser, Subcommand, ValueEnum};

pub use dataset::*;
pub use mock::{
    DeleteMockArgs, GenerateArgs, GenerateMode, GetMockArgs, ListMocksArgs, MockLogArgs,
    StopMockArgs,
};
pub(crate) use values::{at_least_one, duration};
use values::{count, memory, pair, report_target, size};

pub(crate) const HELP: &str = "\
{about}

Cách dùng: {usage}

{all-args}{after-help}";

const EXIT_CODES: &str = "\
Mã thoát:
  0    Mọi thứ đều đạt
  1    Có test hỏng, script lỗi, không gửi được, hoặc hết giờ
  2    Lệnh sai, hoặc có file không đọc hay ghi được
  129  Đóng cửa sổ terminal
  130  Bấm Ctrl-C
  143  Bị dừng bằng SIGTERM";

const OPEN_EXIT_CODES: &str = "\
Mã thoát:
  0  App đã được gọi
  2  Không có thư mục đó, link sai, hoặc không tìm thấy app";

const SEND_NOTES: &str = "\
Request đã lưu dùng đúng biến, xác thực, cookie, script và két như app, lấy environment đang chọn
trong app khi không có -e. Các cờ chỉ đè cho lần gửi này, không đổi file.

Ví dụ:
  s1post send https://api.example.com/users
  s1post send 'Cửa hàng/Đơn/Xem' -e Staging
  s1post send collections/cua-hang/don/xem.request.yaml -H 'X-Debug: 1'

Mã thoát:
  0  Server trả lời 2xx hoặc 3xx và mọi test đều đạt
  1  Server trả lời mã khác, không gửi được, có test hỏng hoặc script lỗi
  2  Lệnh sai, hoặc có file không đọc hay ghi được";

const SCAN_EXIT_CODES: &str = "\
Mã thoát:
  0  Không thấy bí mật nào
  1  Có chỗ nghi là bí mật
  2  Lệnh sai, hoặc có file không đọc được

Mẫu riêng viết trong app trên máy này cũng được dùng.

Dùng làm pre-commit: ghi dòng `s1post scan` vào .git/hooks/pre-commit. Lệnh xét file đang có trong
thư mục, không xét riêng phần đã `git add`.";

const VAULT_NOTES: &str = "\
Biến môi trường:
  S1POST_VAULT_PASSWORD  Mật khẩu của két, để khỏi bị hỏi khi chạy trong CI
  S1POST_DATA            Thư mục dữ liệu, nếu app không dùng chỗ mặc định";

#[derive(Parser, Debug)]
#[command(
    name = "s1post",
    version,
    about = "Gửi request và chạy collection API từ dòng lệnh",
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

    /// In trợ giúp
    #[arg(short = 'h', long, global = true, action = ArgAction::Help, help_heading = "Khác")]
    help: Option<bool>,
    /// In số phiên bản
    #[arg(
        short = 'V',
        short_alias = 'v',
        long,
        action = ArgAction::Version,
        help_heading = "Khác"
    )]
    version: Option<bool>,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    #[command(flatten)]
    Manage(ManageCommand),
    /// Chạy một hoặc nhiều collection
    #[command(help_template = HELP, override_usage = "s1post run <COLLECTION>... [TÙY CHỌN]", args_override_self = true, after_help = EXIT_CODES)]
    Run(Box<RunArgs>),
    /// In bản tự điền cho shell
    #[command(help_template = HELP, override_usage = "s1post completion <SHELL>", after_help = COMPLETION_EXAMPLES)]
    Completion {
        /// zsh, bash hoặc fish
        #[arg(
            value_name = "SHELL",
            hide_possible_values = true,
            help_heading = "Đối số"
        )]
        shell: Shell,
    },
    /// Đổi một lệnh Newman thành lệnh s1post tương đương
    #[command(help_template = HELP, override_usage = "s1post from-newman [--json] -- <LỆNH NEWMAN>...", after_help = NEWMAN_EXAMPLES)]
    FromNewman {
        /// Cả lệnh trong một cặp nháy, hoặc viết sau dấu --
        #[arg(
            value_name = "LỆNH",
            required = true,
            trailing_var_arg = true,
            allow_hyphen_values = true,
            help_heading = "Đối số"
        )]
        command: Vec<String>,
        /// In ra JSON
        #[arg(long, help_heading = "In kết quả")]
        json: bool,
    },
    /// Gửi một request
    #[command(help_template = HELP, override_usage = "s1post send [METHOD] <URL|REQUEST> [TÙY CHỌN]", after_help = SEND_NOTES)]
    Send(Box<SendArgs>),
    /// Tìm mật khẩu, token và khóa viết thẳng trước khi chúng vào Git
    #[command(help_template = HELP, override_usage = "s1post scan [THƯ MỤC|FILE] [TÙY CHỌN]", after_help = SCAN_EXIT_CODES)]
    Scan(ScanArgs),
    /// Mở app, kèm thư mục của workspace hoặc link s1post:// nếu có
    #[command(help_template = HELP, override_usage = "s1post open [THƯ MỤC|LINK]...", after_help = OPEN_EXIT_CODES)]
    Open(OpenArgs),
    /// Tạo và hỏi dataset: file CSV, JSON, bảng tính thành bảng SQL
    #[command(help_template = HELP, override_usage = "s1post dataset <LỆNH>", subcommand_help_heading = "Lệnh", arg_required_else_help = true)]
    Dataset {
        #[command(subcommand)]
        command: DatasetCommand,
        /// In ra JSON, cả khi hỏng
        #[arg(long, global = true, help_heading = "In kết quả")]
        json: bool,
    },
    /// Chạy và quản lý server giả trong workspace
    #[command(help_template = HELP, override_usage = "s1post mock <LỆNH>", subcommand_help_heading = "Lệnh", arg_required_else_help = true)]
    Mock {
        #[command(subcommand)]
        command: MockCommand,
    },
    /// Xem và thêm mục trong két bí mật của máy, dùng chung với app
    #[command(help_template = HELP, override_usage = "s1post secret <LỆNH>", after_help = VAULT_NOTES, subcommand_help_heading = "Lệnh", arg_required_else_help = true)]
    Secret {
        #[command(subcommand)]
        command: SecretCommand,
    },
    /// Chạy lại collection theo lịch và xem kết quả
    #[cfg(feature = "monitor")]
    #[command(help_template = HELP, override_usage = "s1post monitor <LỆNH>", subcommand_help_heading = "Lệnh", arg_required_else_help = true)]
    Monitor(Box<crate::monitor::MonitorArgs>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Shell {
    Bash,
    Zsh,
    Fish,
}

const COMPLETION_EXAMPLES: &str = "\
Ví dụ:
  echo 'source <(s1post completion zsh)' >> ~/.zshrc
  echo 'source <(s1post completion bash)' >> ~/.bashrc
  s1post completion fish > ~/.config/fish/completions/s1post.fish";

const NEWMAN_EXAMPLES: &str = "\
Ví dụ:
  s1post from-newman 'newman run col.json -e env.json -r cli,junit'";

#[derive(Subcommand, Debug)]
pub enum MockCommand {
    /// Nghe trên máy này và trả lời, tới khi bấm Ctrl-C
    #[command(help_template = HELP, override_usage = "s1post mock run <MOCK> [TÙY CHỌN]")]
    Run(Box<MockRunArgs>),
    /// Sinh mock JavaScript từ collection, tài liệu API hoặc file dữ liệu
    #[command(help_template = HELP, override_usage = "s1post mock generate [NGUỒN]... [TÙY CHỌN]")]
    Generate(Box<GenerateArgs>),
    /// Liệt kê các mock của workspace
    #[command(help_template = HELP, override_usage = "s1post mock list [TÙY CHỌN]")]
    List(ListMocksArgs),
    /// Xem một mock: địa chỉ, nguồn, đang chạy ở đâu
    #[command(help_template = HELP, override_usage = "s1post mock get <MOCK> [TÙY CHỌN]")]
    Get(GetMockArgs),
    /// Dừng mock đang chạy trên máy này
    #[command(help_template = HELP, override_usage = "s1post mock stop <MOCK> [TÙY CHỌN]")]
    Stop(StopMockArgs),
    /// Xóa một mock
    #[command(help_template = HELP, override_usage = "s1post mock delete <MOCK> [TÙY CHỌN]")]
    Delete(DeleteMockArgs),
    /// Xem các lời gọi đã vào mock
    #[command(help_template = HELP, override_usage = "s1post mock log [MOCK] [TÙY CHỌN]")]
    Log(MockLogArgs),
}

#[derive(Args, Debug)]
pub struct MockRunArgs {
    /// Tên, ID hoặc thư mục của mock. Cũng chạy được một file .js hay thư mục mock của Postman
    #[arg(value_name = "MOCK", help_heading = "Đối số")]
    pub mock: String,
    /// Cổng, hoặc "auto" để lấy cổng nào còn trống. Mặc định là cổng ghi trong file của mock
    #[arg(short = 'p', long, value_name = "CỔNG", help_heading = "Server")]
    pub port: Option<String>,
    /// Kịch bản dùng ngay từ đầu
    #[arg(long, value_name = "TÊN", help_heading = "Server")]
    pub scenario: Option<String>,
    /// Cho máy khác trong mạng gọi. Ai trong mạng cũng gọi được
    #[arg(long, help_heading = "Server")]
    pub lan: bool,
    /// Không ghi lời gọi vào lịch sử của app
    #[arg(long, help_heading = "Server")]
    pub no_history: bool,
    /// Cho pm.datasets của mock đọc file nằm ngoài workspace
    #[arg(long, help_heading = "Server")]
    pub allow_outside_files: bool,

    #[command(flatten)]
    pub variables: VariableArgs,

    /// Cách in: auto cho người đọc, ndjson cho chương trình
    #[arg(
        long,
        value_name = "KIỂU",
        default_value = "auto",
        hide_default_value = true,
        hide_possible_values = true,
        help_heading = "In kết quả"
    )]
    pub output: MockOutput,
    /// In cả header và body của từng lời gọi
    #[arg(long, help_heading = "In kết quả")]
    pub verbose: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum MockOutput {
    Auto,
    Ndjson,
}

#[derive(Args, Debug)]
pub struct ScanArgs {
    /// Thư mục của workspace, collection của Postman hoặc một file. Bỏ trống là thư mục đang đứng
    #[arg(
        value_name = "THƯ MỤC|FILE",
        default_value = ".",
        hide_default_value = true,
        help_heading = "Đối số"
    )]
    pub target: PathBuf,
    /// In kết quả dạng JSON
    #[arg(long, help_heading = "Tùy chọn")]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct OpenArgs {
    /// Thư mục của workspace, hoặc link chép từ app. Gõ tắt được là "s1post ."
    #[arg(value_name = "THƯ MỤC|LINK", help_heading = "Đối số")]
    pub targets: Vec<OsString>,
}

#[derive(Subcommand, Debug)]
pub enum SecretCommand {
    /// Thêm một mục vào két. Giá trị được hỏi ở terminal hoặc đọc từ stdin, chỉ in ra ID của mục
    #[command(help_template = HELP, override_usage = "s1post secret create <TÊN> [TÙY CHỌN]", after_help = VAULT_NOTES)]
    Create(CreateSecretArgs),
    /// Liệt kê các mục trong két, không kèm giá trị
    #[command(help_template = HELP, override_usage = "s1post secret list [TÙY CHỌN]", after_help = VAULT_NOTES)]
    List(ListSecretsArgs),
    /// Cho một mục lấy giá trị từ kho ngoài đã nối trong app
    #[command(help_template = HELP, override_usage = "s1post secret link <TÊN> --from <KẾT NỐI> --at <CHỖ>", after_help = VAULT_NOTES)]
    Link(LinkSecretArgs),
    /// Thử lấy giá trị của các mục lấy từ kho ngoài. Không in giá trị
    #[command(help_template = HELP, override_usage = "s1post secret check [TÊN]", after_help = VAULT_NOTES)]
    Check(CheckSecretsArgs),
}

#[derive(Args, Debug)]
pub struct LinkSecretArgs {
    /// Tên mục. Chưa có thì thêm mới
    #[arg(value_name = "TÊN", help_heading = "Đối số")]
    pub name: String,
    /// Tên kết nối tới kho, như trong app
    #[arg(long, value_name = "KẾT NỐI", help_heading = "Mục")]
    pub from: String,
    /// Chỗ lấy trong kho, ví dụ secret/app/prod#password hoặc op://Kho/Mục/mật khẩu
    #[arg(long, value_name = "CHỖ", help_heading = "Mục")]
    pub at: String,
    /// Chỉ cho gửi tới máy này. Dùng được nhiều lần
    #[arg(long, value_name = "MÁY", help_heading = "Mục")]
    pub domain: Vec<String>,
}

#[derive(Args, Debug)]
pub struct CheckSecretsArgs {
    /// Chỉ thử mục này
    #[arg(value_name = "TÊN", help_heading = "Đối số")]
    pub name: Option<String>,
}

#[derive(Args, Debug)]
pub struct CreateSecretArgs {
    /// Tên mục. Trong request viết {{vault:TÊN}}
    #[arg(value_name = "TÊN", help_heading = "Đối số")]
    pub name: String,
    /// Chỉ cho gửi tới máy này, ví dụ api.example.com hoặc *.example.com. Dùng được nhiều lần
    #[arg(long, value_name = "MÁY", help_heading = "Mục")]
    pub domain: Vec<String>,
    /// Ghi chú, ví dụ lấy ở đâu, khi nào hết hạn
    #[arg(long, value_name = "CHỮ", help_heading = "Mục")]
    pub note: Option<String>,
}

#[derive(Args, Debug)]
pub struct ListSecretsArgs {
    /// In ra JSON
    #[arg(long, help_heading = "In kết quả")]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct RunArgs {
    /// File collection v2.1 hoặc v2.0, hoặc collection trong workspace: tên, ID hay thư mục của nó.
    /// Nhiều collection thì chạy lần lượt, biến được giữ sang collection sau
    #[arg(required = true, value_name = "COLLECTION", help_heading = "Đối số")]
    pub collections: Vec<PathBuf>,

    #[command(flatten)]
    pub variables: VariableArgs,

    /// File CSV hoặc JSON, mỗi vòng lặp dùng một dòng
    #[arg(short = 'd', long, value_name = "FILE", help_heading = "Chạy gì")]
    pub iteration_data: Option<PathBuf>,
    /// Lấy dữ liệu của các vòng từ một dataset: đường dẫn file, ID hoặc tên trong workspace
    #[arg(
        long,
        value_name = "DATASET",
        requires = "iteration_data_view",
        conflicts_with = "iteration_data",
        help_heading = "Chạy gì"
    )]
    pub iteration_data_dataset: Option<String>,
    /// View hoặc nguồn của dataset đó, mỗi vòng một dòng
    #[arg(
        long,
        value_name = "VIEW",
        requires = "iteration_data_dataset",
        help_heading = "Chạy gì"
    )]
    pub iteration_data_view: Option<String>,
    /// Giá trị cho từng dấu ? trong view, theo thứ tự. Dùng được nhiều lần
    #[arg(
        long,
        value_name = "GIÁ TRỊ",
        requires = "iteration_data_dataset",
        allow_hyphen_values = true,
        help_heading = "Chạy gì"
    )]
    pub iteration_data_param: Vec<String>,
    /// Khi số vòng nhiều hơn số dòng: last (mặc định) dùng lại dòng cuối, loop quay về dòng đầu,
    /// stop không chạy thêm
    #[arg(
        long,
        value_name = "KIỂU",
        hide_possible_values = true,
        help_heading = "Chạy gì"
    )]
    pub when_rows_end: Option<RowsEnd>,
    /// Số vòng lặp
    #[arg(short = 'n', long, value_name = "SỐ", value_parser = at_least_one, help_heading = "Chạy gì")]
    pub iteration_count: Option<u32>,
    /// Chỉ chạy folder hoặc request này, theo thứ tự trong collection. Dùng được nhiều lần
    #[arg(
        long,
        value_name = "TÊN",
        help_heading = "Chạy gì",
        conflicts_with = "item"
    )]
    pub folder: Vec<String>,
    /// Chỉ chạy các mục này, theo đúng thứ tự đã ghi. Nhận tên, ID hoặc "Folder/Request"
    #[arg(short = 'i', long, value_name = "TÊN", help_heading = "Chạy gì")]
    pub item: Vec<String>,
    /// Chạy theo cách đã lưu trong collection của workspace. Cờ gõ thêm thì thắng
    #[arg(long, value_name = "TÊN", help_heading = "Chạy gì")]
    pub run: Option<String>,
    /// Trỏ một địa chỉ gốc vào mock của workspace: "<địa chỉ> <mock> [kịch bản]". Dùng được nhiều lần
    #[arg(long, value_name = "ĐỊA CHỈ VÀ MOCK", help_heading = "Chạy gì")]
    pub use_mock: Vec<String>,
    /// Những mock của cách chạy đã lưu.
    #[arg(skip)]
    pub mocks: Vec<s1post_store::RunMock>,
    /// Chỉ chạy request mang nhãn này, hoặc nằm trong folder mang nhãn này. Dùng được nhiều lần
    #[arg(long, value_name = "NHÃN", help_heading = "Chạy gì")]
    pub tag: Vec<String>,
    /// Bỏ qua request mang nhãn này. Dùng được nhiều lần
    #[arg(long, value_name = "NHÃN", help_heading = "Chạy gì")]
    pub skip_tag: Vec<String>,

    /// Nghỉ giữa hai request, ví dụ 200, 200ms, 2s
    #[arg(long, value_name = "THỜI GIAN", value_parser = duration, default_value = "0", hide_default_value = true, help_heading = "Nhịp chạy")]
    pub delay_request: Duration,
    /// Giới hạn cho cả lần chạy
    #[arg(long, value_name = "THỜI GIAN", value_parser = duration, help_heading = "Nhịp chạy")]
    pub timeout: Option<Duration>,
    /// Dừng ở chỗ hỏng đầu tiên. "folder" thì test hỏng vẫn chạy tiếp, chỉ dừng khi không gửi được hoặc script lỗi
    #[arg(long, value_name = "KIỂU", num_args = 0..=1, default_missing_value = "failure", value_delimiter = ',', hide_possible_values = true, help_heading = "Nhịp chạy")]
    pub bail: Vec<Bail>,
    /// Số vòng chạy cùng lúc. Mỗi vòng dùng một bản biến và cookie riêng
    #[arg(long, value_name = "SỐ", value_parser = at_least_one, help_heading = "Nhịp chạy")]
    pub threads: Option<u32>,
    /// Các vòng chạy cùng lúc dùng chung cookie
    #[arg(long, help_heading = "Nhịp chạy")]
    pub share_cookies: bool,
    /// Với --retry, mã từ 400 trở lên cũng là hỏng
    #[arg(long, help_heading = "Nhịp chạy")]
    pub retry_on_error_status: bool,

    #[command(flatten)]
    pub network: NetworkArgs,

    /// Ghi environment sau khi chạy
    #[arg(long, value_name = "FILE", help_heading = "Ghi ra file")]
    pub export_environment: Option<PathBuf>,
    /// Ghi globals sau khi chạy
    #[arg(long, value_name = "FILE", help_heading = "Ghi ra file")]
    pub export_globals: Option<PathBuf>,
    /// Ghi collection kèm biến mới sau khi chạy
    #[arg(long, value_name = "FILE", help_heading = "Ghi ra file")]
    pub export_collection: Option<PathBuf>,

    /// Các báo cáo cần có, cách nhau bằng dấu phẩy: cli, json, junit, html, har, ndjson
    #[arg(
        short = 'r',
        long,
        value_name = "KIỂU",
        value_delimiter = ',',
        default_value = "cli",
        hide_default_value = true,
        hide_possible_values = true,
        help_heading = "Báo cáo"
    )]
    pub reporters: Vec<ReporterKind>,
    /// Ghi báo cáo vào file, ví dụ html=ket-qua.html
    #[arg(long, value_name = "KIỂU=FILE", value_parser = report_target, help_heading = "Báo cáo")]
    pub report: Vec<(ReporterKind, PathBuf)>,
    #[command(flatten)]
    pub newman_reports: NewmanReportArgs,
    /// Những gì của Newman đã bị bỏ qua.
    #[arg(skip)]
    pub notes: Vec<String>,
    /// Không in gì ra màn hình
    #[arg(long, help_heading = "Báo cáo")]
    pub silent: bool,
    /// In cả header và body
    #[arg(long, help_heading = "Báo cáo", conflicts_with = "silent")]
    pub verbose: bool,
    /// Luôn thoát với mã 0, kể cả khi có test hỏng
    #[arg(short = 'x', long, help_heading = "Báo cáo")]
    pub suppress_exit_code: bool,

    #[command(flatten)]
    pub display: DisplayArgs,
}

/// Tên cờ của Newman, để lệnh cũ chạy được ngay.
#[derive(Args, Debug)]
pub struct NewmanReportArgs {
    /// File
    #[arg(long, value_name = "FILE", hide = true)]
    pub reporter_json_export: Option<PathBuf>,
    /// File
    #[arg(long, value_name = "FILE", hide = true)]
    pub reporter_junit_export: Option<PathBuf>,
    /// File
    #[arg(long, value_name = "FILE", hide = true)]
    pub reporter_html_export: Option<PathBuf>,
    /// File
    #[arg(long, value_name = "FILE", hide = true)]
    pub reporter_har_export: Option<PathBuf>,
    /// File
    #[arg(long, value_name = "FILE", hide = true)]
    pub reporter_ndjson_export: Option<PathBuf>,
    #[arg(long, alias = "reporter-silent", hide = true)]
    pub reporter_cli_silent: bool,
    #[arg(long, alias = "reporter-show-timestamps", hide = true)]
    pub reporter_cli_show_timestamps: bool,
    #[arg(long, alias = "reporter-no-summary", hide = true)]
    pub reporter_cli_no_summary: bool,
    #[arg(long, alias = "reporter-no-failures", hide = true)]
    pub reporter_cli_no_failures: bool,
    #[arg(long, alias = "reporter-no-assertions", hide = true)]
    pub reporter_cli_no_assertions: bool,
    #[arg(long, alias = "reporter-no-success-assertions", hide = true)]
    pub reporter_cli_no_success_assertions: bool,
    #[arg(long, alias = "reporter-no-console", hide = true)]
    pub reporter_cli_no_console: bool,
    #[arg(long, alias = "reporter-no-banner", hide = true)]
    pub reporter_cli_no_banner: bool,
}

#[derive(Args, Debug)]
pub struct SendArgs {
    /// Địa chỉ, hoặc request đã lưu: đường dẫn file, đường dẫn tên như "Cửa hàng/Đơn/Xem", hay ID.
    /// ":3000/users" là http://localhost:3000/users. Ghi method ở trước nếu cần: "POST URL"
    #[arg(required = true, num_args = 1..=2, value_name = "URL|REQUEST", help_heading = "Đối số")]
    pub target: Vec<String>,

    /// Workspace của request đã lưu: thư mục hoặc tên. Bỏ trống là workspace chứa thư mục hiện tại
    #[arg(
        short,
        long,
        value_name = "THƯ MỤC|TÊN",
        help_heading = "Request đã lưu"
    )]
    pub workspace: Option<String>,
    /// Đồng ý trước khi gửi vào môi trường được đánh dấu là thật
    #[arg(short = 'y', long, help_heading = "Request đã lưu")]
    pub yes: bool,

    /// Method. Mặc định là GET, có body thì POST
    #[arg(short = 'X', long, value_name = "METHOD", help_heading = "Request")]
    pub method: Option<String>,
    /// Header dạng "Tên: giá trị". Dùng được nhiều lần
    #[arg(short = 'H', long, value_name = "HEADER", help_heading = "Request")]
    pub header: Vec<String>,
    /// Body. "@file" đọc từ file, "-" đọc từ stdin, "@@" là chữ @ thật. Kiểu JSON hay form được tự
    /// nhận ra, muốn khác thì thêm -H "Content-Type: ..."
    #[arg(
        short = 'd',
        long,
        visible_alias = "data",
        value_name = "BODY",
        help_heading = "Request",
        group = "payload"
    )]
    pub body: Option<String>,
    /// Một ô của form: "tên=giá trị" hoặc "tên=@file". Dùng được nhiều lần
    #[arg(
        short = 'F',
        long,
        value_name = "Ô",
        help_heading = "Request",
        conflicts_with = "payload"
    )]
    pub form: Vec<String>,
    /// Gửi các ô của --form theo kiểu x-www-form-urlencoded
    #[arg(long, help_heading = "Request", requires = "form")]
    pub urlencoded: bool,

    /// Đăng nhập Basic: "tên:mật khẩu"
    #[arg(short = 'u', long, value_name = "TÊN:MẬT KHẨU", help_heading = "Xác thực", conflicts_with_all = ["bearer", "auth"])]
    pub user: Option<String>,
    /// Token cho header Authorization: Bearer
    #[arg(
        long,
        value_name = "TOKEN",
        help_heading = "Xác thực",
        conflicts_with = "auth"
    )]
    pub bearer: Option<String>,
    /// Kiểu xác thực khác: oauth2, digest, awsv4, oauth1, jwt, hawk, ntlm, apikey, edgegrid, asap.
    /// oauth2 tự lấy token khi có grant_type=client_credentials hoặc password
    #[arg(long, value_name = "KIỂU", help_heading = "Xác thực")]
    pub auth: Option<String>,
    /// Tham số cho --auth, ví dụ accessKey=AK. Dùng được nhiều lần
    #[arg(long, value_name = "TÊN=GIÁ TRỊ", value_parser = pair, help_heading = "Xác thực", requires = "auth")]
    pub auth_param: Vec<(String, String)>,

    #[command(flatten)]
    pub variables: VariableArgs,

    /// File JavaScript chạy trước khi gửi
    #[arg(long, value_name = "FILE", help_heading = "Script")]
    pub script_before: Option<PathBuf>,
    /// File JavaScript chạy sau khi nhận response, thường để viết test
    #[arg(long, value_name = "FILE", help_heading = "Script")]
    pub script_after: Option<PathBuf>,

    #[command(flatten)]
    pub network: NetworkArgs,

    /// Chỉ in body, không in dòng trạng thái và header
    #[arg(short = 'b', long, help_heading = "In kết quả")]
    pub body_only: bool,
    /// In cả request đã gửi và thời gian từng bước
    #[arg(
        short = 'v',
        long,
        help_heading = "In kết quả",
        conflicts_with = "body_only"
    )]
    pub verbose: bool,
    /// In toàn bộ kết quả thành một dòng JSON
    #[arg(long, help_heading = "In kết quả", conflicts_with_all = ["body_only", "verbose"])]
    pub json: bool,
    /// Ghi body vào file
    #[arg(short = 'o', long, value_name = "FILE", help_heading = "In kết quả")]
    pub output: Option<PathBuf>,
    /// Ghi mọi lượt gửi nhận ra file HAR
    #[arg(long, value_name = "FILE", help_heading = "In kết quả")]
    pub har: Option<PathBuf>,

    #[command(flatten)]
    pub display: DisplayArgs,
}

#[derive(Args, Debug, Clone, Default)]
#[command(next_help_heading = "Biến")]
pub struct VariableArgs {
    /// File environment, hoặc tên environment của workspace. Dùng nhiều lần thì cái sau đè cái trước
    #[arg(short = 'e', long, value_name = "FILE")]
    pub environment: Vec<PathBuf>,
    /// File globals
    #[arg(short = 'g', long, value_name = "FILE")]
    pub globals: Option<PathBuf>,
    /// Trả lời một câu hỏi dạng {{?Mã OTP}}. Dùng được nhiều lần
    #[arg(long, value_name = "TÊN=GIÁ TRỊ", value_parser = pair)]
    pub answer: Vec<(String, String)>,
    /// Đặt một biến environment. Dùng được nhiều lần
    #[arg(long, value_name = "TÊN=GIÁ TRỊ", value_parser = pair)]
    pub env_var: Vec<(String, String)>,
    /// Đặt một biến global. Dùng được nhiều lần
    #[arg(long, value_name = "TÊN=GIÁ TRỊ", value_parser = pair)]
    pub global_var: Vec<(String, String)>,
    /// File .env, dùng trong request bằng {{env:TÊN}}
    #[arg(long, value_name = "FILE")]
    pub env_file: Vec<PathBuf>,
    /// Cho {{env:TÊN}} đọc cả biến môi trường của máy. Chỉ bật với collection bạn tin
    #[arg(long)]
    pub system_env: bool,
    /// Cho script đọc và ghi két bí mật của máy qua pm.vault. Chỉ bật với collection bạn tin
    #[arg(long)]
    pub allow_vault_scripts: bool,
    /// File dataset cho pm.datasets, dùng được nhiều lần. Không đưa file nào thì script thấy dataset
    /// của workspace
    #[arg(long, value_name = "ĐƯỜNG DẪN")]
    pub dataset: Vec<PathBuf>,
    /// Không gửi request còn biến chưa khai báo
    #[arg(long)]
    pub require_variables: bool,
}

#[derive(Args, Debug, Default)]
#[command(next_help_heading = "Mạng")]
pub struct NetworkArgs {
    /// Server được im lặng nhiều nhất bao lâu
    #[arg(long, value_name = "THỜI GIAN", value_parser = duration)]
    pub timeout_request: Option<Duration>,
    /// Giới hạn cho mỗi script
    #[arg(long, value_name = "THỜI GIAN", value_parser = duration)]
    pub timeout_script: Option<Duration>,
    /// Bộ nhớ cho script, tính bằng MB, ví dụ 512 hoặc 1GB. Mặc định là 256
    #[arg(long, value_name = "MB", value_parser = memory)]
    pub script_memory: Option<usize>,
    /// Response lớn hơn thế này thì báo lỗi, ví dụ 50MB
    #[arg(long, value_name = "KÍCH THƯỚC", value_parser = size)]
    pub max_response_size: Option<u64>,
    /// Giới hạn phần header của response, ví dụ 64KB
    #[arg(long, value_name = "KÍCH THƯỚC", value_parser = size)]
    pub max_header_size: Option<u64>,
    /// Số lần chạy lại request bị hỏng
    #[arg(
        long,
        value_name = "SỐ",
        value_parser = count,
        default_value_t = 0,
        hide_default_value = true
    )]
    pub retry: u32,
    /// Nghỉ giữa hai lần chạy lại
    #[arg(long, value_name = "THỜI GIAN", value_parser = duration, default_value = "1s", hide_default_value = true)]
    pub retry_delay: Duration,
    /// Dựng và ký request rồi in ra, không gửi
    #[arg(long)]
    pub dry_run: bool,
    /// Không theo chuyển hướng
    #[arg(long)]
    pub ignore_redirects: bool,
    /// Số lần chuyển hướng nhiều nhất
    #[arg(long, value_name = "SỐ", value_parser = count)]
    pub max_redirects: Option<u32>,
    /// Phiên bản HTTP: 1, 2 hoặc auto
    #[arg(long, value_name = "BẢN", value_parser = ["1", "2", "auto"], hide_possible_values = true)]
    pub http: Option<String>,
    /// Không kiểm tra chứng chỉ của server
    #[arg(short = 'k', long)]
    pub insecure: bool,
    /// Không lưu và không gửi cookie
    #[arg(long)]
    pub no_cookies: bool,
    /// Cách mã hóa URL: new như Postman hiện nay, old như các bản Postman trước đây
    #[arg(long, value_name = "CÁCH", value_parser = ["new", "old"], hide_possible_values = true)]
    pub url_rules: Option<String>,
    /// Đọc cookie từ file trước khi chạy
    #[arg(long, value_name = "FILE")]
    pub cookie_jar: Option<PathBuf>,
    /// Ghi cookie ra file sau khi chạy
    #[arg(long, value_name = "FILE")]
    pub export_cookie_jar: Option<PathBuf>,
    /// Proxy, ví dụ http://127.0.0.1:8080 hoặc socks5://127.0.0.1:1080
    #[arg(long, value_name = "URL", conflicts_with = "no_proxy")]
    pub proxy: Option<String>,
    /// Đi thẳng, bỏ qua HTTP_PROXY và các biến proxy khác
    #[arg(long)]
    pub no_proxy: bool,
    /// Dùng proxy đặt trong System Settings của macOS
    #[arg(long, conflicts_with = "no_proxy")]
    pub system_proxy: bool,
    /// Ép tên miền về một IP: "host:cổng:ip"
    #[arg(long, value_name = "HOST:CỔNG:IP")]
    pub resolve: Vec<String>,
    /// Chứng chỉ client, PEM hoặc PFX
    #[arg(long, value_name = "FILE")]
    pub ssl_client_cert: Option<PathBuf>,
    /// Khóa của chứng chỉ client
    #[arg(long, value_name = "FILE", requires = "ssl_client_cert")]
    pub ssl_client_key: Option<PathBuf>,
    /// Mật khẩu của chứng chỉ client
    #[arg(long, value_name = "MẬT KHẨU", requires = "ssl_client_cert")]
    pub ssl_client_passphrase: Option<String>,
    /// File JSON liệt kê chứng chỉ client theo URL, cùng dạng với Newman
    #[arg(long, value_name = "FILE")]
    pub ssl_client_cert_list: Option<PathBuf>,
    /// File PEM chứa CA cần tin thêm
    #[arg(long, value_name = "FILE")]
    pub ssl_extra_ca_certs: Vec<PathBuf>,
    /// Ghi khóa phiên TLS ra file để Wireshark giải mã
    #[arg(long, value_name = "FILE")]
    pub tls_key_log: Option<PathBuf>,
    /// Lấy khóa AWS từ profile này trong ~/.aws
    #[arg(long, value_name = "TÊN", num_args = 0..=1, default_missing_value = "default")]
    pub aws_profile: Option<String>,
    /// Thư mục chứa các file mà request gửi đi. Mặc định là thư mục hiện tại
    #[arg(long, value_name = "THƯ MỤC")]
    pub working_dir: Option<PathBuf>,
    /// Cho request đọc file nằm ngoài thư mục đó
    #[arg(long, conflicts_with = "no_insecure_file_read")]
    pub allow_outside_files: bool,
    #[arg(long, hide = true)]
    pub no_insecure_file_read: bool,
    /// Gửi kèm một mã ngẫu nhiên trong header này, ví dụ X-Request-Id
    #[arg(long, value_name = "TÊN HEADER")]
    pub request_id_header: Option<String>,
}

#[derive(Args, Debug)]
#[command(next_help_heading = "Hiển thị")]
pub struct DisplayArgs {
    /// Tô màu: on, off hoặc auto
    #[arg(
        long,
        value_name = "KIỂU",
        default_value = "auto",
        hide_default_value = true,
        hide_possible_values = true
    )]
    pub color: Color,
    /// Không dùng ký hiệu đặc biệt
    #[arg(long)]
    pub disable_unicode: bool,
    /// Hiện cả giá trị bí mật thay vì ****
    #[arg(long)]
    pub show_secrets: bool,
}

impl RunArgs {
    /// Mọi file được đọc, để không báo cáo nào đè lên chúng.
    pub fn inputs(&self) -> Vec<&Path> {
        let own = self.collections.iter().chain(&self.iteration_data);
        let own = own.map(PathBuf::as_path);
        let dataset = self.iteration_data_dataset.iter().map(Path::new);
        own.chain(dataset)
            .chain(self.variables.inputs())
            .chain(self.network.inputs())
            .collect()
    }
}

impl SendArgs {
    pub fn inputs(&self) -> Vec<&Path> {
        let scripts = self.script_before.iter().chain(&self.script_after);
        let own = scripts.map(PathBuf::as_path);
        own.chain(self.variables.inputs())
            .chain(self.network.inputs())
            .collect()
    }
}

impl VariableArgs {
    pub fn inputs(&self) -> impl Iterator<Item = &Path> {
        let files = self.environment.iter().chain(&self.globals);
        let files = files.chain(&self.env_file).chain(&self.dataset);
        files.map(PathBuf::as_path)
    }
}

impl NetworkArgs {
    pub fn inputs(&self) -> impl Iterator<Item = &Path> {
        let files = [
            &self.cookie_jar,
            &self.ssl_client_cert,
            &self.ssl_client_key,
            &self.ssl_client_cert_list,
        ];
        let files = files.into_iter().flatten().chain(&self.ssl_extra_ca_certs);
        files.map(PathBuf::as_path)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Color {
    On,
    Off,
    Auto,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Bail {
    Failure,
    Folder,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum RowsEnd {
    Last,
    Loop,
    Stop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum ReporterKind {
    Cli,
    Json,
    Junit,
    Html,
    Har,
    Ndjson,
}

impl ReporterKind {
    pub fn name(&self) -> String {
        let value = self.to_possible_value();
        value.map_or_else(String::new, |value| value.get_name().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    use super::*;

    #[test]
    fn definition_is_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn zero_iterations_would_silently_run_nothing() {
        assert_eq!(run(&["c.json", "-n", "1"]).iteration_count, Some(1));
        assert!(Cli::try_parse_from(["s1post", "run", "c", "-n", "0"]).is_err());
    }

    fn run(args: &[&str]) -> RunArgs {
        let all = ["s1post", "run"].iter().chain(args);
        match Cli::try_parse_from(all).unwrap().command {
            Command::Run(args) => *args,
            _ => unreachable!(),
        }
    }

    #[test]
    fn accepts_newman_flags() {
        let args = run(&[
            "c.json",
            "-e",
            "e.json",
            "-g",
            "g.json",
            "-d",
            "d.csv",
            "-n",
            "2",
            "--folder",
            "A",
            "--folder",
            "B",
            "--env-var",
            "a=1",
            "--global-var",
            "b=2",
            "--delay-request",
            "100",
            "--timeout",
            "1000",
            "--timeout-request",
            "2000",
            "--timeout-script",
            "3000",
            "--bail",
            "folder",
            "-x",
            "-k",
            "--ignore-redirects",
            "--cookie-jar",
            "j",
            "--export-cookie-jar",
            "k",
            "--ssl-client-cert",
            "c",
            "--ssl-client-key",
            "k",
            "--ssl-client-passphrase",
            "p",
            "--ssl-client-cert-list",
            "l",
            "--ssl-extra-ca-certs",
            "ca",
            "--working-dir",
            ".",
            "--no-insecure-file-read",
            "--export-environment",
            "oe",
            "--export-globals",
            "og",
            "--export-collection",
            "oc",
            "-r",
            "cli,json,junit",
            "--reporter-json-export",
            "r.json",
            "--reporter-junit-export",
            "r.xml",
            "--color",
            "off",
            "--disable-unicode",
            "--verbose",
        ]);
        assert_eq!(args.folder, ["A", "B"]);
        assert_eq!(
            args.reporters,
            [ReporterKind::Cli, ReporterKind::Json, ReporterKind::Junit]
        );
        assert_eq!(args.delay_request, Duration::from_millis(100));
    }

    #[test]
    fn the_last_value_of_a_repeated_flag_wins() {
        let args = run(&[
            "c.json", "-n", "2", "-k", "-n", "3", "-k", "--folder", "A", "--folder", "B",
        ]);
        assert_eq!((args.iteration_count, args.folder.len()), (Some(3), 2));
        // Body là dữ liệu, bỏ lặng lẽ thì mất.
        assert!(Cli::try_parse_from(["s1post", "send", "u", "-d", "a", "-d", "b"]).is_err());
    }

    #[test]
    fn bail_takes_an_optional_value() {
        assert_eq!(run(&["c.json", "--bail"]).bail, [Bail::Failure]);
        assert_eq!(run(&["c.json"]).bail, []);
        let both = run(&["c.json", "--bail", "folder,failure"]).bail;
        assert_eq!(both, [Bail::Folder, Bail::Failure]);
    }

    #[test]
    fn report_names_its_file() {
        let args = run(&["c.json", "--report", "html=a=b.html"]);
        assert_eq!(
            args.report,
            [(ReporterKind::Html, PathBuf::from("a=b.html"))]
        );
        assert!(Cli::try_parse_from(["s1post", "run", "c", "--report", "pdf=x"]).is_err());
    }
}
