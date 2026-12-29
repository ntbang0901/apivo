use std::process::ExitCode;

fn main() -> ExitCode {
    apivo_server::command::run(std::env::args_os().collect())
}
