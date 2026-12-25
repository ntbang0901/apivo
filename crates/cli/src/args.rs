use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use clap::{ArgAction, Args, Parser, Subcommand, ValueEnum};

const HELP: &str = "\
{about}

Cách dùng: {usage}

{all-args}{after-help}";

const EXIT_CODES: &str = "\
Mã thoát:
  0    Mọi thứ đều đạt
  1    Có test hỏng, script lỗi, không gửi được, hoặc hết giờ
  2    Lệnh sai, hoặc có file không đọc hay ghi được
  130  Bấm Ctrl-C
  143  Bị dừng bằng SIGTERM";

const SEND_EXIT_CODES: &str = "\
Mã thoát:
  0  Server trả lời 2xx hoặc 3xx và mọi test đều đạt
  1  Server trả lời mã khác, không gửi được, có test hỏng hoặc script lỗi
  2  Lệnh sai, hoặc có file không đọc hay ghi được";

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
    #[arg(short = 'V', long, action = ArgAction::Version, help_heading = "Khác")]
    version: Option<bool>,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Chạy một hoặc nhiều collection Postman
    #[command(help_template = HELP, override_usage = "s1post run <COLLECTION>... [TÙY CHỌN]", args_override_self = true, after_help = EXIT_CODES)]
    Run(Box<RunArgs>),
    /// Gửi một request
    #[command(help_template = HELP, override_usage = "s1post send [METHOD] <URL> [TÙY CHỌN]", after_help = SEND_EXIT_CODES)]
    Send(Box<SendArgs>),
}

#[derive(Args, Debug)]
pub struct RunArgs {
    /// File collection v2.1 hoặc v2.0. Nhiều file thì chạy lần lượt, biến được giữ sang file sau
    #[arg(required = true, value_name = "COLLECTION", help_heading = "Đối số")]
    pub collections: Vec<PathBuf>,

    #[command(flatten)]
    pub variables: VariableArgs,

    /// File CSV hoặc JSON, mỗi vòng lặp dùng một dòng
    #[arg(short = 'd', long, value_name = "FILE", help_heading = "Chạy gì")]
    pub iteration_data: Option<PathBuf>,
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

    /// Nghỉ giữa hai request, ví dụ 200, 200ms, 2s
    #[arg(long, value_name = "THỜI GIAN", value_parser = duration, default_value = "0", hide_default_value = true, help_heading = "Nhịp chạy")]
    pub delay_request: Duration,
    /// Giới hạn cho cả lần chạy
    #[arg(long, value_name = "THỜI GIAN", value_parser = duration, help_heading = "Nhịp chạy")]
    pub timeout: Option<Duration>,
    /// Dừng ở chỗ hỏng đầu tiên. "folder" thì test hỏng vẫn chạy tiếp, chỉ dừng khi không gửi được hoặc script lỗi
    #[arg(long, value_name = "KIỂU", num_args = 0..=1, default_missing_value = "failure", value_delimiter = ',', hide_possible_values = true, help_heading = "Nhịp chạy")]
    pub bail: Vec<Bail>,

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
    #[arg(long, value_name = "FILE", hide = true)]
    pub reporter_json_export: Option<PathBuf>,
    #[arg(long, value_name = "FILE", hide = true)]
    pub reporter_junit_export: Option<PathBuf>,
    #[arg(long, value_name = "FILE", hide = true)]
    pub reporter_html_export: Option<PathBuf>,
    #[arg(long, value_name = "FILE", hide = true)]
    pub reporter_har_export: Option<PathBuf>,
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
    /// Địa chỉ. ":3000/users" là http://localhost:3000/users. Ghi method ở trước nếu cần: "POST URL"
    #[arg(required = true, num_args = 1..=2, value_name = "URL", help_heading = "Đối số")]
    pub target: Vec<String>,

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
    /// Kiểu xác thực khác: oauth2, digest, awsv4, oauth1, jwt, hawk, ntlm, apikey, edgegrid, asap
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

#[derive(Args, Debug)]
#[command(next_help_heading = "Biến")]
pub struct VariableArgs {
    /// File environment. Dùng nhiều lần thì file sau đè file trước
    #[arg(short = 'e', long, value_name = "FILE")]
    pub environment: Vec<PathBuf>,
    /// File globals
    #[arg(short = 'g', long, value_name = "FILE")]
    pub globals: Option<PathBuf>,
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
    /// Không gửi request còn biến chưa khai báo
    #[arg(long)]
    pub require_variables: bool,
}

#[derive(Args, Debug)]
#[command(next_help_heading = "Mạng")]
pub struct NetworkArgs {
    /// Server được im lặng nhiều nhất bao lâu
    #[arg(long, value_name = "THỜI GIAN", value_parser = duration)]
    pub timeout_request: Option<Duration>,
    /// Giới hạn cho mỗi script
    #[arg(long, value_name = "THỜI GIAN", value_parser = duration)]
    pub timeout_script: Option<Duration>,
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
        own.chain(self.variables.inputs())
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
        files.chain(&self.env_file).map(PathBuf::as_path)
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

fn split_unit(text: &str) -> (&str, &str) {
    let at = text
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(text.len());
    text.split_at(at)
}

/// Số trần là mili giây, giống Newman.
fn duration(text: &str) -> Result<Duration, String> {
    let (number, unit) = split_unit(text);
    let seconds = match unit {
        "" | "ms" => 0.001,
        "s" => 1.0,
        "m" => 60.0,
        "h" => 3600.0,
        _ => {
            return Err(format!(
                "không hiểu đơn vị \"{unit}\", dùng ms, s, m hoặc h"
            ));
        }
    };
    let number: f64 = number
        .parse()
        .map_err(|_| "cần một con số, ví dụ 500 hoặc 2s".to_owned())?;
    Duration::try_from_secs_f64(number * seconds).map_err(|_| "số quá lớn".to_owned())
}

/// Số trần là byte, 1 KB là 1000 byte, giống cách chương trình in kích thước.
fn size(text: &str) -> Result<u64, String> {
    let (number, unit) = split_unit(text);
    let scale = match unit.trim().to_ascii_uppercase().as_str() {
        "" | "B" => 1.0,
        "KB" => 1e3,
        "MB" => 1e6,
        "GB" => 1e9,
        _ => {
            return Err(format!(
                "không hiểu đơn vị \"{unit}\", dùng B, KB, MB hoặc GB"
            ));
        }
    };
    let number: f64 = number
        .parse()
        .map_err(|_| "cần một con số, ví dụ 50MB".to_owned())?;
    Ok((number * scale) as u64)
}

fn count(text: &str) -> Result<u32, String> {
    text.parse()
        .map_err(|_| "cần một số nguyên từ 0 trở lên".to_owned())
}

fn at_least_one(text: &str) -> Result<u32, String> {
    let count = text.parse().ok().filter(|count| *count > 0);
    count.ok_or_else(|| "cần một số nguyên từ 1 trở lên".to_owned())
}

fn pair(text: &str) -> Result<(String, String), String> {
    match text.split_once('=') {
        Some((name, value)) if !name.is_empty() => Ok((name.to_owned(), value.to_owned())),
        _ => Err("cần dạng TÊN=GIÁ TRỊ".to_owned()),
    }
}

fn report_target(text: &str) -> Result<(ReporterKind, PathBuf), String> {
    let (kind, path) = pair(text).map_err(|_| "cần dạng KIỂU=FILE".to_owned())?;
    let kind = ReporterKind::from_str(&kind, true)
        .map_err(|_| format!("không có kiểu báo cáo \"{kind}\""))?;
    Ok((kind, path.into()))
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
    fn durations_accept_units() {
        for (text, millis) in [
            ("250", 250),
            ("250ms", 250),
            ("1.5s", 1500),
            ("2m", 120_000),
            ("1h", 3_600_000),
        ] {
            assert_eq!(duration(text), Ok(Duration::from_millis(millis)), "{text}");
        }
        for text in ["", "abc", "5 phút", "1.2.3", "-1", "99999999999999999999h"] {
            assert!(duration(text).is_err(), "{text}");
        }
    }

    #[test]
    fn sizes_accept_units() {
        for (text, bytes) in [
            ("0", 0),
            ("1500", 1500),
            ("64KB", 64_000),
            ("1.5mb", 1_500_000),
            ("2 GB", 2_000_000_000),
            ("10B", 10),
        ] {
            assert_eq!(size(text), Ok(bytes), "{text}");
        }
        for text in ["", "MB", "-1", "5 lít", "1e99GB"] {
            assert!(size(text).is_err(), "{text}");
        }
    }

    #[test]
    fn zero_iterations_would_silently_run_nothing() {
        assert_eq!(run(&["c.json", "-n", "1"]).iteration_count, Some(1));
        assert!(Cli::try_parse_from(["s1post", "run", "c", "-n", "0"]).is_err());
    }

    #[test]
    fn a_value_may_contain_equal_signs() {
        assert_eq!(pair("k=v=w"), Ok(("k".to_owned(), "v=w".to_owned())));
        assert_eq!(pair("k="), Ok(("k".to_owned(), String::new())));
        assert!(pair("=v").is_err() && pair("k").is_err());
    }

    fn run(args: &[&str]) -> RunArgs {
        let all = ["s1post", "run"].iter().chain(args);
        match Cli::try_parse_from(all).unwrap().command {
            Command::Run(args) => *args,
            Command::Send(_) => unreachable!(),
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
