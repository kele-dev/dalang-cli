//! The `dalang` command. The binary is a thin `main.rs`; everything lives here so tests
//! can run it in-process with their own environment and fake CLIs.

mod run;

use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};
use dalang_adapters::HostEnv;
use dalang_core::{AuthMode, CliId, TaskKind};

pub use run::RUNS_DIR;

#[derive(Debug, Parser)]
#[command(
    name = "dalang",
    version,
    about = "Let one coding CLI hand tasks to other coding CLIs, within each provider's terms."
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Run one task on one worker CLI and print its normalized result.
    Run(RunArgs),
}

#[derive(Debug, Args)]
pub(crate) struct RunArgs {
    /// What the worker should do. Read from stdin when left out or `-`.
    pub goal: Option<String>,

    /// Worker CLI. v0.0 has claude and codex.
    #[arg(long, value_enum)]
    pub cli: CliArg,

    /// Task kind. v0.0 runs read-only kinds only.
    #[arg(long, value_enum, default_value = "explore")]
    pub kind: KindArg,

    /// Model name passed to the worker CLI.
    #[arg(long)]
    pub model: Option<String>,

    /// Login mode. Subscription is opt-in and only for CLIs the ToS table allows.
    #[arg(long, value_enum, default_value = "api_key")]
    pub auth: AuthArg,

    /// Working directory of the worker (default: current directory).
    #[arg(short = 'C', long = "cwd")]
    pub cwd: Option<PathBuf>,

    /// Print result.json to stdout instead of the summary.
    #[arg(long)]
    pub json: bool,

    /// Total time limit in seconds.
    #[arg(long, default_value_t = 900.0, value_parser = positive_secs)]
    pub timeout: f64,

    /// Longest stretch without output, in seconds.
    #[arg(long, default_value_t = 120.0, value_parser = positive_secs)]
    pub idle_timeout: f64,

    /// Seconds between the soft stop and the hard kill.
    #[arg(long, default_value_t = 10.0, value_parser = positive_secs)]
    pub grace: f64,
}

fn positive_secs(s: &str) -> Result<f64, String> {
    let v: f64 = s
        .parse()
        .map_err(|_| format!("{s:?} is not a number of seconds"))?;
    if v.is_finite() && v > 0.0 && v <= 7.0 * 24.0 * 3600.0 {
        Ok(v)
    } else {
        Err("must be more than 0 and at most one week".into())
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum CliArg {
    Claude,
    Codex,
}

impl From<CliArg> for CliId {
    fn from(c: CliArg) -> Self {
        match c {
            CliArg::Claude => CliId::Claude,
            CliArg::Codex => CliId::Codex,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum KindArg {
    Explore,
    Review,
    Research,
}

impl From<KindArg> for TaskKind {
    fn from(k: KindArg) -> Self {
        match k {
            KindArg::Explore => TaskKind::Explore,
            KindArg::Review => TaskKind::Review,
            KindArg::Research => TaskKind::Research,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum AuthArg {
    #[value(name = "api_key", alias = "api-key")]
    ApiKey,
    Subscription,
}

impl From<AuthArg> for AuthMode {
    fn from(a: AuthArg) -> Self {
        match a {
            AuthArg::ApiKey => AuthMode::ApiKey,
            AuthArg::Subscription => AuthMode::Subscription,
        }
    }
}

/// Runs `dalang` with explicit arguments, environment and streams, and returns the exit code.
pub fn main_with(
    args: Vec<OsString>,
    host: HostEnv,
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(e) => {
            let code = if e.use_stderr() { 2 } else { 0 };
            let text = e.render().to_string();
            let _ = if e.use_stderr() {
                write!(stderr, "{text}")
            } else {
                write!(stdout, "{text}")
            };
            return code;
        }
    };

    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            let _ = writeln!(
                stderr,
                "dalang: error [internal]: cannot start the runtime: {e}"
            );
            return dalang_core::ErrorKind::Internal.exit_code();
        }
    };

    match cli.command {
        Command::Run(args) => runtime.block_on(run::cmd_run(args, host, stdin, stdout, stderr)),
    }
}
