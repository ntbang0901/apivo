use std::{error::Error, io::Write, net::Ipv4Addr, path::PathBuf, sync::Arc, time::Duration};

use clap::Parser;
use s1post_bridge::{Bridge, new_token, router};
use s1post_local::FileKey;
use s1post_service::{App, Options, Shell};
use tokio::{io::AsyncReadExt, net::TcpListener};

/// Chạy phần ruột của app và mở giao diện trong trình duyệt trên máy này.
#[derive(Parser)]
struct Args {
    /// Thư mục dữ liệu của app. Đừng dùng thư mục của app thật khi đang thử.
    #[arg(long)]
    data: PathBuf,
    /// 0 là để hệ điều hành chọn.
    #[arg(long, default_value_t = 4170)]
    port: u16,
    /// Thư mục giao diện đã build.
    #[arg(long)]
    dist: Option<PathBuf>,
    /// Mã vào cửa. Bỏ trống là sinh mã mới.
    #[arg(long)]
    token: Option<String>,
    /// Cho dùng terminal tích hợp, chạy shell ở đường dẫn này. Mặc định là tắt, vì ai có mã vào cửa
    /// cũng sẽ chạy được lệnh trên máy.
    #[arg(long)]
    shell: Option<PathBuf>,
    /// Cho cài lệnh s1post vào thư mục này. Dùng được nhiều lần, chỗ nên dùng đứng trước.
    #[arg(long)]
    bin: Vec<PathBuf>,
    /// Tự tắt khi stdin đóng, để không còn chạy sau khi chương trình gọi nó đã tắt.
    #[arg(long)]
    stop_with_stdin: bool,
    /// Không tự chạy monitor theo giờ, để test tự gọi từng lượt bằng `s1post monitor tick`.
    #[arg(long)]
    no_clock: bool,
}

fn main() -> Result<(), Box<dyn Error>> {
    let runtime = tokio::runtime::Runtime::new()?;
    let served = runtime.block_on(serve(Args::parse()));
    // Thả runtime là đứng đợi mọi việc đang chạy ở luồng riêng, mà đọc stdin hay ghi vào terminal
    // có shell không chịu đọc thì không bao giờ xong. Chừa một lúc cho việc đang ghi file.
    runtime.shutdown_timeout(Duration::from_secs(2));
    served
}

async fn serve(args: Args) -> Result<(), Box<dyn Error>> {
    let app = App::start(Options {
        key: Arc::new(FileKey(args.data.join("key"))),
        data_dir: args.data,
        shell: args.shell.map_or(Shell::Off, Shell::Program),
        program: program(),
        bin_dirs: args.bin,
    })?;
    app.diary().watch_panics();
    match args.no_clock {
        // Vẫn phải báo cho giao diện khi tiến trình khác vừa chạy monitor.
        true => app.hear_others(),
        false => app.keep_time(),
    }
    let token = match args.token {
        Some(token) => token,
        None => new_token()?,
    };
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, args.port)).await?;
    let port = listener.local_addr()?.port();
    println!("http://127.0.0.1:{port}/#token={token}");
    std::io::stdout().flush()?;
    let bridge = Bridge {
        app,
        token,
        dist: args.dist,
    };
    let serving = axum::serve(listener, router(bridge));
    tokio::select! {
        result = serving => result?,
        () = closed(), if args.stop_with_stdin => {}
        result = tokio::signal::ctrl_c() => result?,
    }
    Ok(())
}

/// Lệnh `s1post` build cùng chỗ với chương trình này.
fn program() -> Option<PathBuf> {
    let beside = format!("s1post{}", std::env::consts::EXE_SUFFIX);
    let beside = std::env::current_exe().ok()?.with_file_name(beside);
    beside.is_file().then_some(beside)
}

async fn closed() {
    let mut stdin = tokio::io::stdin();
    let mut buffer = [0; 256];
    while stdin.read(&mut buffer).await.is_ok_and(|count| count > 0) {}
}
