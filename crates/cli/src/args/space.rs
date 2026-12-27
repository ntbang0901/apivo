//! Cờ của các lệnh về workspace trên máy, `status` và `init`.

use std::path::PathBuf;

use clap::{Args, Subcommand, ValueEnum};

use super::{Common, HELP};

pub(super) const WORKSPACE_EXAMPLES: &str = "\
Ví dụ:
  s1post workspace list
  s1post workspace context --json
  s1post workspace create ~/api/cua-hang --name 'Cửa hàng'
  s1post workspace activity --limit 5";

pub(super) const INIT_EXAMPLES: &str = "\
Đứng ở repo có sẵn file khác thì workspace được tạo trong thư mục s1post/.

Ví dụ:
  s1post init
  s1post init --spec docs/openapi.yaml --agent-note
  s1post init ./kiem-thu-api --name 'Kiểm thử API' --dry-run

Mã thoát:
  0  Đã dựng xong, hoặc workspace đã có sẵn
  2  Lệnh sai, hoặc thấy nhiều file đặc tả mà chưa chọn bằng --spec";

#[derive(Subcommand, Debug)]
pub enum WorkspaceCommand {
    /// Liệt kê workspace app đã mở trên máy này
    #[command(help_template = HELP, override_usage = "s1post workspace list [TÙY CHỌN]")]
    List {
        /// Chỉ những cái có tên hay đường dẫn chứa chữ này
        #[arg(long, value_name = "CHỮ", help_heading = "Lọc")]
        filter: Option<String>,
        /// Gồm cả workspace đã lưu trữ
        #[arg(long, help_heading = "Lọc")]
        all: bool,
    },
    /// Xem tên, chỗ đặt và số phần tử của một workspace
    #[command(help_template = HELP, override_usage = "s1post workspace get [WORKSPACE]")]
    Get {
        /// Tên hoặc thư mục. Bỏ trống là workspace chứa thư mục hiện tại
        #[arg(value_name = "WORKSPACE", help_heading = "Đối số")]
        place: Option<String>,
    },
    /// Toàn cảnh workspace: collection, request, environment, mock và thay đổi gần đây
    #[command(help_template = HELP, override_usage = "s1post workspace context [WORKSPACE] [TÙY CHỌN]")]
    Context {
        /// Tên hoặc thư mục. Bỏ trống là workspace chứa thư mục hiện tại
        #[arg(value_name = "WORKSPACE", help_heading = "Đối số")]
        place: Option<String>,
        /// Chỉ phần này: collections, requests, environments, datasets, mocks, specs, activity. Dùng được
        /// nhiều lần
        #[arg(
            long,
            value_name = "PHẦN",
            help_heading = "Lọc",
            hide_possible_values = true
        )]
        section: Vec<Section>,
        /// Số mục nhiều nhất của mỗi phần. Mặc định là 25
        #[arg(
            long,
            value_name = "SỐ",
            default_value_t = 25,
            hide_default_value = true,
            help_heading = "Lọc"
        )]
        limit: usize,
    },
    /// Tạo workspace mới trong một thư mục
    #[command(help_template = HELP, override_usage = "s1post workspace create <THƯ MỤC> [TÙY CHỌN]")]
    Create {
        /// Thư mục của workspace
        #[arg(value_name = "THƯ MỤC", help_heading = "Đối số")]
        dir: PathBuf,
        /// Tên workspace. Bỏ trống là tên thư mục
        #[arg(long, value_name = "TÊN", help_heading = "Workspace mới")]
        name: Option<String>,
        /// Ghi chú về workspace
        #[arg(
            long,
            visible_alias = "summary",
            value_name = "CHỮ",
            help_heading = "Workspace mới"
        )]
        description: Option<String>,
    },
    /// Xóa workspace: file vào thùng rác của máy, bí mật và lịch sử trên máy bị xóa hẳn
    #[command(help_template = HELP, override_usage = "s1post workspace delete <WORKSPACE> [--yes]")]
    Delete {
        /// Tên hoặc thư mục của workspace
        #[arg(value_name = "WORKSPACE", help_heading = "Đối số")]
        place: String,
    },
    /// Ai đã đổi gì, khi nào: từ các bản app giữ trên máy và từ Git
    #[command(help_template = HELP, override_usage = "s1post workspace activity [WORKSPACE] [TÙY CHỌN]")]
    Activity {
        /// Tên hoặc thư mục của workspace
        #[arg(value_name = "WORKSPACE", help_heading = "Đối số")]
        place: Option<String>,
        /// Số thay đổi nhiều nhất. Mặc định là 20
        #[arg(
            long,
            value_name = "SỐ",
            default_value_t = 20,
            hide_default_value = true,
            help_heading = "Lọc"
        )]
        limit: usize,
        /// Chỉ commit của người có tên chứa chữ này
        #[arg(long, value_name = "TÊN", help_heading = "Lọc")]
        contributor: Option<String>,
        /// Chỉ thay đổi của loại này. Dùng được nhiều lần
        #[arg(long = "type", value_name = "LOẠI", help_heading = "Lọc", value_enum)]
        kinds: Vec<ElementKind>,
        /// In dạng Markdown để dán vào mô tả bản gộp hay báo cáo
        #[arg(long, help_heading = "In kết quả", conflicts_with = "json")]
        markdown: bool,
        /// Chỉ đếm số phần tử thêm, sửa, xóa của mỗi lần, không kể tên
        #[arg(long, help_heading = "In kết quả")]
        brief: bool,
    },
    /// Thêm một thư mục workspace vào danh sách của app
    #[command(help_template = HELP, override_usage = "s1post workspace add <THƯ MỤC>", visible_alias = "connect")]
    Add {
        /// Thư mục của workspace
        #[arg(value_name = "THƯ MỤC", help_heading = "Đối số")]
        dir: PathBuf,
    },
    /// Gỡ khỏi danh sách của app, không đụng file
    #[command(help_template = HELP, override_usage = "s1post workspace forget <WORKSPACE>", visible_alias = "disconnect")]
    Forget {
        /// Tên hoặc thư mục của workspace
        #[arg(value_name = "WORKSPACE", help_heading = "Đối số")]
        place: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Section {
    Collections,
    Requests,
    Environments,
    Datasets,
    Mocks,
    Specs,
    Activity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum ElementKind {
    Collection,
    Folder,
    Request,
    Websocket,
    Grpc,
    Environment,
    Dataset,
    Mock,
}

#[derive(Args, Debug)]
pub struct StatusArgs {
    /// Thư mục cần xem. Bỏ trống là thư mục hiện tại
    #[arg(value_name = "THƯ MỤC", help_heading = "Đối số")]
    pub dir: Option<PathBuf>,
    #[command(flatten)]
    pub common: Common,
}

#[derive(Args, Debug)]
pub struct InitArgs {
    /// Thư mục đặt workspace. Bỏ trống là thư mục hiện tại, hoặc s1post/ khi nó đã có file khác
    #[arg(value_name = "THƯ MỤC", help_heading = "Đối số")]
    pub dir: Option<PathBuf>,
    /// Tên workspace. Bỏ trống là tên thư mục dự án
    #[arg(long, value_name = "TÊN", help_heading = "Workspace mới")]
    pub name: Option<String>,
    /// Nhập file đặc tả này vào workspace. Bỏ trống thì tự tìm trong thư mục
    #[arg(long, value_name = "FILE", help_heading = "Đặc tả")]
    pub spec: Option<PathBuf>,
    /// Không nhập đặc tả nào
    #[arg(long, help_heading = "Đặc tả", conflicts_with = "spec")]
    pub no_spec: bool,
    /// Ghi chỉ dẫn ngắn cho coding agent vào AGENTS.md hoặc CLAUDE.md
    #[arg(long, help_heading = "Coding agent")]
    pub agent_note: bool,
    /// Không hỏi và không ghi chỉ dẫn
    #[arg(long, help_heading = "Coding agent", conflicts_with = "agent_note")]
    pub no_agent_note: bool,
    /// Chỉ cho xem sẽ làm gì
    #[arg(long, help_heading = "Khác")]
    pub dry_run: bool,
    #[command(flatten)]
    pub common: Common,
}
