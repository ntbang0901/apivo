use std::process::ExitCode;

fn main() -> ExitCode {
    s1post_server::command::run(std::env::args_os().collect())
}
