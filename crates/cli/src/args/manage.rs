//! Các lệnh làm việc với workspace mà không mở app.

use clap::{Args, Subcommand, ValueEnum};

use super::{
    CollectionCommand, Color, ConvertArgs, EnvCommand, ExampleCommand, ExportArgs, FolderCommand,
    GlobalsCommand, HELP, ImportArgs, InitArgs, RequestCommand, StatusArgs, WorkspaceCommand,
    exchange::{CONVERT_EXAMPLES, EXPORT_EXAMPLES, IMPORT_EXAMPLES},
    items::{COLLECTION_EXAMPLES, EXAMPLE_EXAMPLES, FOLDER_EXAMPLES, REQUEST_EXAMPLES},
    space::{INIT_EXAMPLES, WORKSPACE_EXAMPLES},
    variables::{ENV_EXAMPLES, GLOBALS_EXAMPLES},
};

#[derive(Args, Debug, Clone, Default)]
pub struct Common {
    /// Thư mục workspace, hoặc tên workspace app đã mở. Bỏ trống là workspace chứa thư mục hiện tại
    #[arg(
        short,
        long,
        global = true,
        value_name = "THƯ MỤC|TÊN",
        help_heading = "Workspace"
    )]
    pub workspace: Option<String>,
    /// In ra JSON cho chương trình đọc. Thông báo khác ra stderr
    #[arg(long, global = true, help_heading = "In kết quả")]
    pub json: bool,
    /// Không in gì ngoài lỗi; chỉ mã thoát nói kết quả
    #[arg(long, global = true, help_heading = "In kết quả")]
    pub silent: bool,
    /// Tô màu các mức lỗi: auto (mặc định), on, off
    #[arg(
        long,
        global = true,
        value_name = "KHI",
        help_heading = "In kết quả",
        hide_possible_values = true
    )]
    pub color: Option<Color>,
    /// Đồng ý trước mọi câu hỏi, cần khi xóa mà không có terminal
    #[arg(short = 'y', long, global = true, help_heading = "Khác")]
    pub yes: bool,
}

#[derive(Subcommand, Debug)]
pub enum ManageCommand {
    /// Liệt kê, xem, tạo và xóa workspace trên máy này
    #[command(help_template = HELP, override_usage = "s1post workspace <VIỆC>", subcommand_help_heading = "Việc", arg_required_else_help = true, after_help = WORKSPACE_EXAMPLES)]
    Workspace {
        #[command(flatten)]
        common: Common,
        #[command(subcommand)]
        command: WorkspaceCommand,
    },
    /// Thư mục này đã sẵn sàng tới đâu: workspace, app, chỉ dẫn cho coding agent
    #[command(help_template = HELP, override_usage = "s1post status [THƯ MỤC]")]
    Status(Box<StatusArgs>),
    /// Dựng workspace trong một repo có sẵn
    #[command(help_template = HELP, override_usage = "s1post init [THƯ MỤC] [TÙY CHỌN]", after_help = INIT_EXAMPLES)]
    Init(Box<InitArgs>),
    /// Xem và sửa environment cùng biến của nó
    #[command(help_template = HELP, override_usage = "s1post env <VIỆC>", subcommand_help_heading = "Việc", arg_required_else_help = true, after_help = ENV_EXAMPLES)]
    Env {
        #[command(flatten)]
        common: Common,
        #[command(subcommand)]
        command: EnvCommand,
    },
    /// Xem và sửa biến toàn cục của workspace
    #[command(help_template = HELP, override_usage = "s1post globals <VIỆC>", subcommand_help_heading = "Việc", arg_required_else_help = true, after_help = GLOBALS_EXAMPLES)]
    Globals {
        #[command(flatten)]
        common: Common,
        #[command(subcommand)]
        command: GlobalsCommand,
    },
    /// Xem, tạo, sửa và xóa collection
    #[command(help_template = HELP, override_usage = "s1post collection <VIỆC>", subcommand_help_heading = "Việc", arg_required_else_help = true, after_help = COLLECTION_EXAMPLES)]
    Collection {
        #[command(flatten)]
        common: Common,
        #[command(subcommand)]
        command: CollectionCommand,
    },
    /// Xem, tạo, sửa và xóa folder
    #[command(help_template = HELP, override_usage = "s1post folder <VIỆC>", subcommand_help_heading = "Việc", arg_required_else_help = true, after_help = FOLDER_EXAMPLES)]
    Folder {
        #[command(flatten)]
        common: Common,
        #[command(subcommand)]
        command: FolderCommand,
    },
    /// Xem, tạo, sửa và xóa request đã lưu
    #[command(help_template = HELP, override_usage = "s1post request <VIỆC>", subcommand_help_heading = "Việc", arg_required_else_help = true, after_help = REQUEST_EXAMPLES)]
    Request {
        #[command(flatten)]
        common: Common,
        #[command(subcommand)]
        command: RequestCommand,
    },
    /// Xem, tạo, sửa và xóa ví dụ của request
    #[command(help_template = HELP, override_usage = "s1post example <VIỆC>", subcommand_help_heading = "Việc", arg_required_else_help = true, after_help = EXAMPLE_EXAMPLES)]
    Example {
        #[command(flatten)]
        common: Common,
        #[command(subcommand)]
        command: ExampleCommand,
    },
    /// Nhập file, thư mục, link hay chữ dán của app khác vào workspace
    #[command(help_template = HELP, override_usage = "s1post import <NGUỒN>... [TÙY CHỌN]", after_help = IMPORT_EXAMPLES)]
    Import(Box<ImportArgs>),
    /// Xuất collection, environment ra file cho Postman hay app khác
    #[command(help_template = HELP, override_usage = "s1post export [CHỖ]... [TÙY CHỌN]", after_help = EXPORT_EXAMPLES)]
    Export(Box<ExportArgs>),
    /// Đổi file của app khác sang định dạng khác, không cần workspace
    #[command(help_template = HELP, override_usage = "s1post convert <NGUỒN>... [TÙY CHỌN]", after_help = CONVERT_EXAMPLES)]
    Convert(Box<ConvertArgs>),
    /// Mô tả các lệnh, hoặc một phần tử, cho người và coding agent
    #[command(help_template = HELP, override_usage = "s1post describe [CHỖ] [TÙY CHỌN]", after_help = DESCRIBE_EXAMPLES)]
    Describe(Box<DescribeArgs>),
    /// Kiểm tra file của workspace trước khi commit hay gộp
    #[command(help_template = HELP, override_usage = "s1post lint [CHỖ] [TÙY CHỌN]", after_help = LINT_EXAMPLES)]
    Lint(Box<LintArgs>),
    /// Tìm request, collection, folder, environment, dataset, mock, spec và workspace
    #[command(help_template = HELP, override_usage = "s1post search [CHỮ] [TÙY CHỌN]", after_help = SEARCH_EXAMPLES)]
    Search(Box<SearchArgs>),
}

#[derive(Args, Debug)]
pub struct DescribeArgs {
    /// Collection, folder, request, environment, dataset, mock, hay globals. Bỏ trống là tả các lệnh
    #[arg(value_name = "CHỖ", help_heading = "Đối số")]
    pub place: Option<String>,
    /// In tài liệu mọi lệnh dạng Markdown
    #[arg(long, help_heading = "In kết quả", conflicts_with_all = ["place", "json"])]
    pub markdown: bool,
    /// In trang man, ví dụ để ghi vào ~/.local/share/man/man1/s1post.1
    #[arg(long, help_heading = "In kết quả", conflicts_with_all = ["place", "json", "markdown"])]
    pub man: bool,
    #[command(flatten)]
    pub common: Common,
}

const DESCRIBE_EXAMPLES: &str = "\
Ví dụ:
  s1post describe --json
  s1post describe 'Cửa hàng/Đơn/Xem'";

#[derive(Args, Debug)]
pub struct SearchArgs {
    /// Chữ cần tìm ở mọi chỗ, không phân biệt hoa thường và dấu
    #[arg(value_name = "CHỮ", help_heading = "Đối số")]
    pub text: Option<String>,
    /// Chỉ tìm loại này: request, collection, folder, environment, dataset, mock, workspace, spec.
    /// Dùng được nhiều lần
    #[arg(
        long,
        value_name = "LOẠI",
        help_heading = "Lọc",
        hide_possible_values = true
    )]
    pub kind: Vec<SearchKind>,
    /// Chỉ request dùng method này
    #[arg(long, value_name = "METHOD", help_heading = "Lọc")]
    pub method: Option<String>,
    /// Chỉ mục có nhãn này
    #[arg(long, value_name = "NHÃN", help_heading = "Lọc")]
    pub tag: Option<String>,
    /// Chỉ tìm trong collection hay folder này
    #[arg(long = "in", value_name = "NƠI", help_heading = "Lọc")]
    pub within: Option<String>,
    /// Biểu thức trên các trường kind, name, method, url, tag, auth, collection, path, variable,
    /// type, id, workspaceId, collectionId, requestId, environmentId, datasetId, mockId
    #[arg(long, value_name = "BIỂU THỨC", help_heading = "Lọc")]
    pub filter: Option<String>,
    /// Cùng điều kiện đó ở dạng JSON, thắng --filter: {"$and":[{"method":{"$eq":"GET"}}]}
    #[arg(long, value_name = "JSON", help_heading = "Lọc")]
    pub filter_json: Option<String>,
    /// Phân biệt hoa thường
    #[arg(long, help_heading = "Lọc")]
    pub case: bool,
    /// Chữ cần tìm là biểu thức chính quy
    #[arg(long, help_heading = "Lọc")]
    pub regex: bool,
    /// Tìm trong mọi workspace app đã mở trên máy này
    #[arg(long, help_heading = "Lọc", conflicts_with = "within")]
    pub all_workspaces: bool,
    /// Số kết quả nhiều nhất được in. Mặc định là 50
    #[arg(
        short = 'n',
        long,
        value_name = "SỐ",
        default_value_t = 50,
        hide_default_value = true,
        help_heading = "In kết quả"
    )]
    pub limit: usize,
    /// Bỏ qua chừng này kết quả đầu, lấy từ `nextCursor` của lượt trước
    #[arg(
        long,
        value_name = "SỐ",
        default_value_t = 0,
        hide_default_value = true,
        help_heading = "In kết quả"
    )]
    pub cursor: usize,
    #[command(flatten)]
    pub common: Common,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SearchKind {
    Request,
    Collection,
    Folder,
    Environment,
    Dataset,
    Mock,
    Workspace,
    Spec,
}

#[derive(Args, Debug)]
pub struct LintArgs {
    /// Chỉ kiểm tra chỗ này: file, thư mục, "globals", hoặc tên collection, environment, request
    #[arg(value_name = "CHỖ", help_heading = "Đối số")]
    pub place: Option<String>,
    /// Sửa những lỗi sửa được: ID trùng và tên file không khớp
    #[arg(long, help_heading = "Sửa")]
    pub fix: bool,
    /// Cùng với --fix, bỏ luôn các khóa lạ trong file
    #[arg(long, help_heading = "Sửa", requires = "fix")]
    pub drop_unknown: bool,
    /// Chỉ kiểm tra script: đúng cú pháp, chỉ dùng pm.* có thật, không còn ${...} của SoapUI
    #[arg(long, help_heading = "Kiểm gì")]
    pub scripts: bool,
    /// Cùng với --scripts, biểu thức Groovy chưa chuyển chỉ là cảnh báo
    #[arg(long, help_heading = "Kiểm gì", requires = "scripts")]
    pub allow_pending: bool,
    /// Mức nào thì trả mã thoát 1: warning hay error
    #[arg(
        short,
        long,
        hide_possible_values = true,
        hide_default_value = true,
        value_name = "MỨC",
        default_value = "error",
        help_heading = "Kiểm gì"
    )]
    pub fail_severity: Severity,
    /// Dạng in: github (chú thích cho GitHub Actions), gitlab (báo cáo Code Quality) hay csv
    #[arg(
        long,
        hide_possible_values = true,
        value_name = "DẠNG",
        conflicts_with = "json",
        help_heading = "In kết quả"
    )]
    pub format: Option<LintFormat>,
    #[command(flatten)]
    pub common: Common,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, ValueEnum)]
pub enum Severity {
    Warning,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum LintFormat {
    Github,
    Gitlab,
    Csv,
}

impl ManageCommand {
    pub fn common(&self) -> &Common {
        match self {
            Self::Env { common, .. }
            | Self::Globals { common, .. }
            | Self::Collection { common, .. }
            | Self::Folder { common, .. }
            | Self::Request { common, .. }
            | Self::Example { common, .. }
            | Self::Workspace { common, .. } => common,
            Self::Status(args) => &args.common,
            Self::Init(args) => &args.common,
            Self::Describe(args) => &args.common,
            Self::Import(args) => &args.common,
            Self::Export(args) => &args.common,
            Self::Convert(args) => &args.common,
            Self::Lint(args) => &args.common,
            Self::Search(args) => &args.common,
        }
    }
}

const LINT_EXAMPLES: &str = "\
Mã thoát:
  0  Không có lỗi
  1  Có lỗi, hoặc có cảnh báo khi --fail-severity warning
  2  Lệnh sai, hoặc không đọc được workspace

Ví dụ:
  s1post lint
  s1post lint 'Cửa hàng' --fix
  s1post lint --format github";

const SEARCH_EXAMPLES: &str = "\
Ví dụ:
  s1post search đơn
  s1post search /api/v1 --kind request --method POST
  s1post search --filter 'method IN (PUT, PATCH) AND tag != cũ' --json
  s1post search thanh-toan --all-workspaces";
