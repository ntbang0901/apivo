use clap::Args;

pub(crate) const LOGIN_NOTES: &str = "\
With no SERVER, the server this machine already knows is used. A server with a self-signed \
certificate is added with its invite link, which carries the certificate's fingerprint.

Without a terminal nothing is asked: use --with-api-key, or set APIVO_TOKEN and APIVO_SERVER and \
skip signing in.

Examples:
  apivo login https://apivo.example.com
  echo \"$KEY\" | apivo login https://apivo.example.com --with-api-key";

pub(crate) const WHOAMI_NOTES: &str = "\
The key used is, in this order: --api-key, APIVO_TOKEN, the sign-in saved by apivo login.

Environment variables:
  APIVO_TOKEN   API key
  APIVO_SERVER  Server address or invite link

Exit codes:
  0  The server accepted the key
  1  The key was refused, or the server could not be reached
  2  Not signed in, or an invalid command";

#[derive(Args, Debug)]
pub struct LoginArgs {
    /// Server address or invite link
    #[arg(value_name = "SERVER", help_heading = "Arguments")]
    pub server: Option<String>,
    /// Sign in with an API key. Without a value it is read from stdin, or typed hidden
    #[arg(long, value_name = "KEY", num_args = 0..=1, help_heading = "Sign-in")]
    pub with_api_key: Option<Option<String>>,
    /// Ask for the username and password here, even where a browser could be used
    #[arg(long, help_heading = "Sign-in")]
    pub no_browser: bool,
    /// What this machine is called in the list of devices
    #[arg(long, value_name = "NAME", help_heading = "Sign-in")]
    pub name: Option<String>,
}

#[derive(Args, Debug)]
pub struct LogoutArgs {
    /// Server address, when signed in to more than one
    #[arg(value_name = "SERVER", help_heading = "Arguments")]
    pub server: Option<String>,
}

#[derive(Args, Debug)]
pub struct WhoamiArgs {
    /// Server address or invite link
    #[arg(long, value_name = "SERVER", help_heading = "Server")]
    pub server: Option<String>,
    /// Use this API key. Prefer APIVO_TOKEN, which does not stay in the shell history
    #[arg(long, value_name = "KEY", help_heading = "Server")]
    pub api_key: Option<String>,
    /// Print JSON for programs
    #[arg(long, help_heading = "Output")]
    pub json: bool,
}
