//! Các lệnh làm việc với workspace mà không mở app.

use clap::{Args, Subcommand, ValueEnum};

use super::{
    ConvertArgs, ExportArgs, HELP, ImportArgs, InitArgs, StatusArgs, WorkspaceCommand,
    exchange::{CONVERT_EXAMPLES, EXPORT_EXAMPLES, IMPORT_EXAMPLES},
    space::{INIT_EXAMPLES, WORKSPACE_EXAMPLES},
};

#[derive(Args, Debug, Clone, Default)]
pub struct Common {
    /// Thư mục workspace, hoặc tên workspace app đã mở. Bỏ trống là workspace chứa thư mục hiện tại
    #[arg(
        long,
        global = true,
        value_name = "THƯ MỤC|TÊN",
        help_heading = "Workspace"
    )]
    pub workspace: Option<String>,
    /// In ra JSON cho chương trình đọc. Thông báo khác ra stderr
    #[arg(long, global = true, help_heading = "In kết quả")]
    pub json: bool,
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
    /// Tìm request, collection, folder, environment, mock, spec và workspace
    #[command(help_template = HELP, override_usage = "s1post search [CHỮ] [TÙY CHỌN]", after_help = SEARCH_EXAMPLES)]
    Search(Box<SearchArgs>),
}

#[derive(Args, Debug)]
pub struct DescribeArgs {
    /// Collection, folder, request hay environment. Bỏ trống là tả các lệnh
    #[arg(value_name = "CHỖ", help_heading = "Đối số")]
    pub place: Option<String>,
    /// In tài liệu mọi lệnh dạng Markdown
    #[arg(long, help_heading = "In kết quả", conflicts_with_all = ["place", "json"])]
    pub markdown: bool,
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
    /// Chỉ tìm loại này: request, collection, folder, environment, mock, workspace, spec. Dùng được
    /// nhiều lần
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
    /// Biểu thức trên các trường kind, name, method, url, tag, auth, collection, path, variable
    #[arg(long, value_name = "BIỂU THỨC", help_heading = "Lọc")]
    pub filter: Option<String>,
    /// Phân biệt hoa thường
    #[arg(long, help_heading = "Lọc")]
    pub case: bool,
    /// Chữ cần tìm là biểu thức chính quy
    #[arg(long, help_heading = "Lọc")]
    pub regex: bool,
    /// Tìm trong mọi workspace app đã mở trên máy này
    #[arg(long, help_heading = "Lọc", conflicts_with = "within")]
    pub all_workspaces: bool,
    /// Số kết quả nhiều nhất được in
    #[arg(
        long,
        value_name = "SỐ",
        default_value_t = 50,
        help_heading = "In kết quả"
    )]
    pub limit: usize,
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
        long,
        hide_possible_values = true,
        hide_default_value = true,
        value_name = "MỨC",
        default_value = "error",
        help_heading = "Kiểm gì"
    )]
    pub fail_severity: Severity,
    /// Dạng in: chú thích cho GitHub Actions hay báo cáo Code Quality của GitLab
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

const ENV_EXAMPLES: &str = "\
Ví dụ:
  s1post env list
  s1post env create Staging url=https://staging.example.com --extends Chung
  s1post env set Prod url=https://api.example.com
  echo \"$TOKEN\" | s1post env set Prod token --secret
  s1post env get Prod url";

const GLOBALS_EXAMPLES: &str = "\
Ví dụ:
  s1post globals get
  s1post globals set version=2 region=vn
  s1post globals unset region";

#[derive(Subcommand, Debug)]
pub enum EnvCommand {
    /// Liệt kê environment
    #[command(help_template = HELP, override_usage = "s1post env list")]
    List,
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
}

const COLLECTION_EXAMPLES: &str = "\
Ví dụ:
  s1post collection list
  s1post collection create 'Cửa hàng' --description 'API bán hàng'
  s1post collection get 'Cửa hàng' --json
  s1post collection update 'Cửa hàng' --auth bearer --bearer '{{token}}'
  s1post collection delete 'Cửa hàng' --yes";

const REQUEST_CREATE_EXAMPLES: &str = "\
Ví dụ:
  s1post request create 'Cửa hàng/Đơn' 'Tạo đơn' --url '{{base}}/don' --body '{\"so\": 1}'";

const REQUEST_UPDATE_EXAMPLES: &str = "\
Ví dụ:
  s1post request update 'Cửa hàng/Đơn/Xem' --method POST --header 'Accept: application/json'
  s1post request update 'Cửa hàng/Đơn/Xem' --body @don.json --script-after @kiem.js
  s1post request update Xem --auth bearer --bearer '{{token}}' --description @mo-ta.md";

const SET_EXAMPLES: &str = "\
Ví dụ:
  s1post env set Prod url=https://api.example.com timeout=30
  echo \"$TOKEN\" | s1post env set Prod token --secret
  s1post env set Prod apiKey --vault khoa-that";

const FOLDER_EXAMPLES: &str = "\
Ví dụ:
  s1post folder create 'Cửa hàng' 'Đơn hàng'
  s1post folder update 'Cửa hàng/Đơn hàng' --name Đơn
  s1post folder delete 'Cửa hàng/Đơn' --yes";

const REQUEST_EXAMPLES: &str = "\
Phần tử được chỉ bằng đường dẫn file, đường dẫn tên như 'Cửa hàng/Đơn/Xem', hoặc ID.

Ví dụ:
  s1post request list 'Cửa hàng'
  s1post request create 'Cửa hàng/Đơn' Xem --url '{{base}}/don/:id' --path-param id=1
  s1post request update 'Cửa hàng/Đơn/Xem' --method POST --header 'Accept: application/json' --body @don.json
  cat script.js | s1post request update Xem --script-after -";

const EXAMPLE_EXAMPLES: &str = "\
Ví dụ:
  s1post example list 'Cửa hàng/Đơn/Xem'
  s1post example create 'Cửa hàng/Đơn/Xem' 'Không thấy' --status 404 --body '{\"error\":\"không thấy\"}'
  s1post example delete 'Cửa hàng/Đơn/Xem/Không thấy' --yes";

#[derive(Subcommand, Debug)]
pub enum CollectionCommand {
    /// Liệt kê collection
    #[command(help_template = HELP, override_usage = "s1post collection list")]
    List,
    /// Xem một collection và mọi thứ bên trong
    #[command(help_template = HELP, override_usage = "s1post collection get <COLLECTION>")]
    Get {
        /// Tên, ID hoặc thư mục của collection
        #[arg(value_name = "COLLECTION", help_heading = "Đối số")]
        item: String,
    },
    /// Tạo collection mới
    #[command(help_template = HELP, override_usage = "s1post collection create <TÊN> [TÙY CHỌN]", visible_aliases = ["new", "add"])]
    Create {
        /// Tên phần tử mới
        #[arg(value_name = "TÊN", help_heading = "Đối số")]
        name: String,
        #[command(flatten)]
        change: Box<SharedChange>,
    },
    /// Chấm collection sẵn sàng cho AI agent tới đâu, kèm chỗ cần sửa
    #[command(help_template = HELP, override_usage = "s1post collection score <COLLECTION> [TÙY CHỌN]")]
    Score {
        /// Tên, ID hoặc thư mục của collection
        #[arg(value_name = "COLLECTION", help_heading = "Đối số")]
        item: String,
        /// Điểm thấp hơn mức này thì mã thoát 1
        #[arg(long, value_name = "ĐIỂM", value_parser = clap::value_parser!(u8).range(0..=100), help_heading = "Chấm")]
        min_score: Option<u8>,
    },
    /// Sửa tên, mô tả, xác thực hay script của collection
    #[command(help_template = HELP, override_usage = "s1post collection update <COLLECTION> [TÙY CHỌN]", args_override_self = true)]
    Update {
        /// Tên, ID hoặc thư mục của collection
        #[arg(value_name = "COLLECTION", help_heading = "Đối số")]
        item: String,
        /// Tên mới
        #[arg(long, value_name = "TÊN", help_heading = "Nội dung")]
        name: Option<String>,
        #[command(flatten)]
        change: Box<SharedChange>,
    },
    /// Xóa collection. File vào thùng rác của app
    #[command(help_template = HELP, override_usage = "s1post collection delete <COLLECTION> [--yes]", visible_alias = "rm")]
    Delete {
        /// Tên, ID hoặc thư mục của collection
        #[arg(value_name = "COLLECTION", help_heading = "Đối số")]
        item: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum FolderCommand {
    /// Liệt kê folder, trong cả workspace hoặc trong một collection hay folder
    #[command(help_template = HELP, override_usage = "s1post folder list [NƠI]")]
    List {
        /// Collection hay folder
        #[arg(value_name = "NƠI", help_heading = "Đối số")]
        place: Option<String>,
    },
    /// Xem một folder và mọi thứ bên trong
    #[command(help_template = HELP, override_usage = "s1post folder get <FOLDER>")]
    Get {
        /// Tên, ID hoặc thư mục của folder
        #[arg(value_name = "FOLDER", help_heading = "Đối số")]
        item: String,
    },
    /// Tạo folder trong một collection hay folder
    #[command(help_template = HELP, override_usage = "s1post folder create <NƠI> <TÊN> [TÙY CHỌN]", visible_alias = "add")]
    Create {
        /// Collection hay folder sẽ chứa nó
        #[arg(value_name = "NƠI", help_heading = "Đối số")]
        place: String,
        /// Tên phần tử mới
        #[arg(value_name = "TÊN", help_heading = "Đối số")]
        name: String,
        #[command(flatten)]
        change: Box<SharedChange>,
    },
    /// Sửa tên, mô tả, xác thực hay script của folder
    #[command(help_template = HELP, override_usage = "s1post folder update <FOLDER> [TÙY CHỌN]", args_override_self = true)]
    Update {
        /// Tên, ID hoặc thư mục của folder
        #[arg(value_name = "FOLDER", help_heading = "Đối số")]
        item: String,
        /// Tên mới
        #[arg(long, value_name = "TÊN", help_heading = "Nội dung")]
        name: Option<String>,
        #[command(flatten)]
        change: Box<SharedChange>,
    },
    /// Xóa folder. File vào thùng rác của app
    #[command(help_template = HELP, override_usage = "s1post folder delete <FOLDER> [--yes]", visible_alias = "rm")]
    Delete {
        /// Tên, ID hoặc thư mục của folder
        #[arg(value_name = "FOLDER", help_heading = "Đối số")]
        item: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum RequestCommand {
    /// Liệt kê request, trong cả workspace hoặc trong một collection hay folder
    #[command(help_template = HELP, override_usage = "s1post request list [NƠI] [TÙY CHỌN]")]
    List {
        /// Collection hay folder
        #[arg(value_name = "NƠI", help_heading = "Đối số")]
        place: Option<String>,
        /// Chỉ request dùng method này
        #[arg(long, value_name = "METHOD", help_heading = "Lọc")]
        method: Option<String>,
    },
    /// Xem một request
    #[command(help_template = HELP, override_usage = "s1post request get <REQUEST> [TÙY CHỌN]")]
    Get {
        /// Tên, ID hoặc file của request
        #[arg(value_name = "REQUEST", help_heading = "Đối số")]
        item: String,
        /// Hiện cả giá trị trông như bí mật
        #[arg(long, help_heading = "In kết quả")]
        show_secrets: bool,
    },
    /// Tạo request trong một collection hay folder
    #[command(help_template = HELP, override_usage = "s1post request create <NƠI> <TÊN> [TÙY CHỌN]", visible_alias = "add", args_override_self = true, after_help = REQUEST_CREATE_EXAMPLES)]
    Create {
        /// Collection hay folder sẽ chứa nó
        #[arg(value_name = "NƠI", help_heading = "Đối số")]
        place: String,
        /// Tên phần tử mới
        #[arg(value_name = "TÊN", help_heading = "Đối số")]
        name: String,
        #[command(flatten)]
        change: Box<RequestChange>,
    },
    /// Sửa request, nhiều thay đổi ghi một lần
    #[command(help_template = HELP, override_usage = "s1post request update <REQUEST> [TÙY CHỌN]", args_override_self = true, after_help = REQUEST_UPDATE_EXAMPLES)]
    Update {
        /// Tên, ID hoặc file của request
        #[arg(value_name = "REQUEST", help_heading = "Đối số")]
        item: String,
        /// Tên mới
        #[arg(long, value_name = "TÊN", help_heading = "Nội dung")]
        name: Option<String>,
        #[command(flatten)]
        change: Box<RequestChange>,
    },
    /// Xóa request. File vào thùng rác của app
    #[command(help_template = HELP, override_usage = "s1post request delete <REQUEST> [--yes]", visible_alias = "rm")]
    Delete {
        /// Tên, ID hoặc file của request
        #[arg(value_name = "REQUEST", help_heading = "Đối số")]
        item: String,
    },
}

/// Phần xác thực và script, chung cho collection, folder và request.
#[derive(Args, Debug, Default)]
pub struct SharedChange {
    /// Ghi chú dạng Markdown. @file đọc từ file, - đọc từ stdin
    #[arg(long, value_name = "CHỮ", help_heading = "Nội dung")]
    pub description: Option<String>,
    /// Nhãn, thay mọi nhãn đang có. Dùng được nhiều lần, "--tag ''" bỏ hết
    #[arg(long, value_name = "NHÃN", help_heading = "Nội dung")]
    pub tag: Vec<String>,
    /// Kiểu xác thực như bearer, basic, apikey. "none" là không xác thực, "inherit" lấy của cấp chứa
    #[arg(long, value_name = "KIỂU", help_heading = "Xác thực")]
    pub auth: Option<String>,
    /// Tham số của kiểu xác thực, đặt tên như Postman. Dùng được nhiều lần
    #[arg(long, value_name = "TÊN=GIÁ TRỊ", help_heading = "Xác thực")]
    pub auth_param: Vec<String>,
    /// Basic: tên đăng nhập, và mật khẩu dạng {{biến}}
    #[arg(long, value_name = "TÊN:MẬT KHẨU", help_heading = "Xác thực")]
    pub user: Option<String>,
    /// Bearer: token dạng {{biến}}
    #[arg(long, value_name = "TOKEN", help_heading = "Xác thực")]
    pub bearer: Option<String>,
    /// Script chạy trước khi gửi. @file đọc từ file, - đọc từ stdin, chữ trống là bỏ
    #[arg(long, value_name = "SCRIPT", help_heading = "Script")]
    pub script_before: Option<String>,
    /// Script chạy sau khi nhận response
    #[arg(long, value_name = "SCRIPT", help_heading = "Script")]
    pub script_after: Option<String>,
}

#[derive(Args, Debug, Default)]
pub struct RequestChange {
    /// Địa chỉ. Có phần sau dấu ? thì thay cả các query param, không thì giữ nguyên chúng
    #[arg(long, value_name = "URL", help_heading = "Gửi gì")]
    pub url: Option<String>,
    /// Method
    #[arg(short = 'X', long, value_name = "METHOD", help_heading = "Gửi gì")]
    pub method: Option<String>,
    /// Đặt header, thay header cùng tên. Dùng được nhiều lần
    #[arg(
        short = 'H',
        long,
        value_name = "TÊN: GIÁ TRỊ",
        help_heading = "Gửi gì"
    )]
    pub header: Vec<String>,
    /// Bỏ header. Dùng được nhiều lần
    #[arg(long, value_name = "TÊN", help_heading = "Gửi gì")]
    pub remove_header: Vec<String>,
    /// Đặt query param. Dùng được nhiều lần
    #[arg(long, value_name = "TÊN=GIÁ TRỊ", help_heading = "Gửi gì")]
    pub param: Vec<String>,
    /// Bỏ query param. Dùng được nhiều lần
    #[arg(long, value_name = "TÊN", help_heading = "Gửi gì")]
    pub remove_param: Vec<String>,
    /// Giá trị cho đoạn :tên trong URL. Dùng được nhiều lần
    #[arg(long, value_name = "TÊN=GIÁ TRỊ", help_heading = "Gửi gì")]
    pub path_param: Vec<String>,
    /// Body. @file đọc nội dung file, - đọc từ stdin. Với GraphQL là câu query
    #[arg(
        short = 'd',
        long,
        value_name = "BODY",
        help_heading = "Body",
        conflicts_with = "form"
    )]
    pub body: Option<String>,
    /// Loại body: none, json, xml, html, javascript, text, form, multipart, file, graphql. Với file
    /// thì --body là đường dẫn
    #[arg(
        long,
        value_name = "LOẠI",
        help_heading = "Body",
        hide_possible_values = true
    )]
    pub body_type: Option<BodyType>,
    /// Một ô của form, tên=giá trị hoặc tên=@đường-dẫn-file. Dùng được nhiều lần
    #[arg(short = 'F', long, value_name = "Ô", help_heading = "Body")]
    pub form: Vec<String>,
    #[command(flatten)]
    pub shared: SharedChange,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum BodyType {
    None,
    Json,
    Xml,
    Html,
    Javascript,
    Text,
    Form,
    Multipart,
    File,
    Graphql,
}

#[derive(Subcommand, Debug)]
pub enum ExampleCommand {
    /// Liệt kê ví dụ của một request
    #[command(help_template = HELP, override_usage = "s1post example list <REQUEST>")]
    List {
        /// Tên, ID hoặc file của request
        #[arg(value_name = "REQUEST", help_heading = "Đối số")]
        request: String,
    },
    /// Xem một ví dụ
    #[command(help_template = HELP, override_usage = "s1post example get <REQUEST/VÍ DỤ|ID>")]
    Get {
        /// Đường dẫn tên của request rồi tên ví dụ, hoặc ID của ví dụ
        #[arg(value_name = "VÍ DỤ", help_heading = "Đối số")]
        item: String,
        /// Hiện cả giá trị trông như bí mật
        #[arg(long, help_heading = "In kết quả")]
        show_secrets: bool,
    },
    /// Thêm ví dụ cho một request
    #[command(help_template = HELP, override_usage = "s1post example create <REQUEST> <TÊN> [TÙY CHỌN]", visible_alias = "add", args_override_self = true)]
    Create {
        /// Tên, ID hoặc file của request
        #[arg(value_name = "REQUEST", help_heading = "Đối số")]
        request: String,
        /// Tên phần tử mới
        #[arg(value_name = "TÊN", help_heading = "Đối số")]
        name: String,
        #[command(flatten)]
        change: ExampleChange,
    },
    /// Sửa ví dụ
    #[command(help_template = HELP, override_usage = "s1post example update <REQUEST/VÍ DỤ|ID> [TÙY CHỌN]", args_override_self = true)]
    Update {
        /// Đường dẫn tên của request rồi tên ví dụ, hoặc ID của ví dụ
        #[arg(value_name = "VÍ DỤ", help_heading = "Đối số")]
        item: String,
        /// Tên mới
        #[arg(long, value_name = "TÊN", help_heading = "Ví dụ")]
        name: Option<String>,
        #[command(flatten)]
        change: ExampleChange,
    },
    /// Xóa ví dụ khỏi request
    #[command(help_template = HELP, override_usage = "s1post example delete <REQUEST/VÍ DỤ|ID> [--yes]", visible_alias = "rm")]
    Delete {
        /// Đường dẫn tên của request rồi tên ví dụ, hoặc ID của ví dụ
        #[arg(value_name = "VÍ DỤ", help_heading = "Đối số")]
        item: String,
    },
}

#[derive(Args, Debug, Default)]
pub struct ExampleChange {
    /// Mã trạng thái của response
    #[arg(long, value_name = "MÃ", help_heading = "Ví dụ")]
    pub status: Option<u16>,
    /// Đặt header của response. Dùng được nhiều lần
    #[arg(short = 'H', long, value_name = "TÊN: GIÁ TRỊ", help_heading = "Ví dụ")]
    pub header: Vec<String>,
    /// Body của response. @file đọc từ file, - đọc từ stdin
    #[arg(short = 'd', long, value_name = "BODY", help_heading = "Ví dụ")]
    pub body: Option<String>,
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
