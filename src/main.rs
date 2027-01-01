//! Public CLI and private supervisor entry points.
mod access;
mod config;
mod context;
mod db;
mod delegation;
mod evaluations;
mod files;
mod hooks;
mod messages;
mod presentation;
mod processes;
mod providers;
mod runs;
mod sessions;
mod setup;
mod telemetry;
mod workflows;

use access::{Actor, operator_only};
use anyhow::Result;
use clap::{Args, CommandFactory, FromArgMatches, Parser, Subcommand};
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{self, Read},
    path::{Path, PathBuf},
    process::ExitCode,
};

#[derive(Debug)]
struct Fault {
    code: &'static str,
    message: String,
}
impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for Fault {}
fn fail(code: &'static str, msg: impl Into<String>) -> anyhow::Error {
    Fault {
        code,
        message: msg.into(),
    }
    .into()
}
fn require(ok: bool, code: &'static str, msg: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(code, msg)) }
}
fn variable(name: &str) -> Option<String> {
    env::var(name).ok().filter(|s| !s.is_empty())
}
fn string<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}
fn read_input(path: &Path) -> Result<String> {
    let reader: Box<dyn Read> = if path == Path::new("-") {
        Box::new(io::stdin())
    } else {
        Box::new(fs::File::open(path)?)
    };
    let mut result = String::new();
    reader.take(262145).read_to_string(&mut result)?;
    require(
        result.len() <= 262144,
        "content_too_large",
        "Input exceeds 256 KiB.",
    )?;
    Ok(result)
}
#[derive(Args)]
struct Input {
    #[arg(long, required_unless_present = "file", conflicts_with = "file")]
    text: Option<String>,
    #[arg(long)]
    file: Option<PathBuf>,
}
impl Input {
    fn read(&self) -> Result<String> {
        let s = match &self.file {
            Some(path) => read_input(path)?,
            None => self.text.clone().unwrap_or_default(),
        };
        require(
            !s.trim().is_empty(),
            "missing_content",
            "Provide text or a content file.",
        )?;
        require(
            s.len() <= 262144,
            "content_too_large",
            "Input exceeds 256 KiB.",
        )?;
        Ok(s)
    }
}
#[derive(Args)]
struct Page {
    #[arg(long, default_value_t = 20)]
    limit: usize,
    #[arg(long, default_value_t = 0)]
    offset: usize,
}
impl Page {
    fn validate(&self) -> Result<()> {
        require(
            (1..=100).contains(&self.limit) && self.offset <= usize::MAX - 101,
            "invalid_page",
            "Use a limit between 1 and 100 and a nonnegative offset.",
        )
    }
}
struct Home {
    root: PathBuf,
    environment: Option<String>,
    work: Option<String>,
}

#[derive(Parser)]
#[command(
    name = "harness",
    version,
    about = "Local context, session references, evaluations and agent coordination"
)]
struct Cli {
    /// Override the local data directory.
    #[arg(long)]
    root: Option<PathBuf>,
    /// Select the environment owning this operation.
    #[arg(long)]
    environment: Option<String>,
    /// Narrow the operation to an existing work record.
    #[arg(long)]
    work: Option<String>,
    /// Emit a machine-readable response.
    #[arg(long)]
    json: bool,
    /// Disable terminal color.
    #[arg(long)]
    plain: bool,
    /// Include the cause of an operational error.
    #[arg(long)]
    debug: bool,
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    /// Prepare storage and optional host integration.
    Setup {
        #[arg(long,value_parser=["codex","claude"])]
        host: Option<String>,
        /// Parent of .codex or .claude. Defaults to HOME. Setup ignores CODEX_HOME.
        #[arg(long)]
        host_home: Option<PathBuf>,
    },
    /// Inspect the runtime and optionally check one host's hooks.
    Doctor {
        /// Check local callback evidence and the host's hook list where available.
        ///
        /// Codex starts its local app server. It may initialize path aliases, system
        /// skills, plugin caches or installation metadata in the active Codex home.
        #[arg(long, value_parser = ["codex", "claude"])]
        host: Option<String>,
    },
    /// Group resources and work into an environment.
    #[command(subcommand)]
    Environment(context::Environment),
    /// Preserve purpose across sessions.
    #[command(subcommand)]
    Work(context::Work),
    /// Bind local resources to the environment.
    #[command(subcommand)]
    Resource(context::Resource),
    /// Query or update scoped Markdown records.
    #[command(subcommand)]
    Record(context::Record),
    /// Capture observations and consolidate knowledge.
    #[command(subcommand)]
    Memory(context::Memory),
    /// Manage operational limits and local adapters.
    #[command(subcommand)]
    Config(config::Command),
    /// Link native history without importing transcripts.
    #[command(subcommand)]
    Session(sessions::Command),
    /// Record or summarize measured session activity.
    #[command(subcommand)]
    Telemetry(telemetry::Command),
    /// Compare evidence from repeatable behavioral trials.
    #[command(subcommand)]
    Eval(evaluations::Command),
    /// Define a reusable graph of assignments.
    #[command(subcommand)]
    Workflow(workflows::Command),
    /// Supervise assignments, handoffs and decisions.
    #[command(subcommand)]
    Run(runs::Command),
    /// Exchange messages and delivery receipts within a run.
    #[command(subcommand)]
    Message(messages::Command),
    /// Process a lifecycle notification on standard input.
    Hook {
        #[arg(long)]
        host: Option<String>,
    },
    #[command(hide = true)]
    Supervise { id: String },
    #[command(hide = true)]
    Guard {
        id: String,
        pid: i32,
        identity: String,
    },
}
fn execute(cli: Cli) -> Result<Value> {
    let mut home = Home::new(cli.root, cli.environment, cli.work)?;
    let current = Actor::current(&home)?;
    let actor = current.as_ref();
    if let Some(a) = actor {
        a.bind(&mut home)?;
    }
    match cli.command {
        Command::Setup { host, host_home } => {
            operator_only(actor)?;
            setup::prepare(&home, host.as_deref(), host_home.as_deref())
        }
        Command::Doctor { host } => {
            if host.is_some() {
                operator_only(actor)?;
            }
            Ok(setup::doctor(&home, host.as_deref()))
        }
        Command::Environment(cmd) => context::environment(&home, actor, cmd),
        Command::Work(cmd) => context::work(&home, actor, cmd),
        Command::Resource(cmd) => context::resource(&home, actor, cmd),
        Command::Record(cmd) => context::record(&home, actor, cmd),
        Command::Memory(cmd) => context::memory(&home, actor, cmd),
        Command::Config(cmd) => config::execute(&home, actor, cmd),
        Command::Session(cmd) => {
            operator_only(actor)?;
            sessions::execute(&home, cmd)
        }
        Command::Telemetry(cmd) => {
            operator_only(actor)?;
            telemetry::execute(&home, cmd)
        }
        Command::Eval(cmd) => {
            operator_only(actor)?;
            evaluations::execute(&home, cmd)
        }
        Command::Workflow(cmd) => workflows::execute(&home, actor, cmd),
        Command::Run(cmd) => runs::execute(&home, actor, cmd),
        Command::Message(cmd) => messages::execute(&home, actor, cmd),
        Command::Hook { host } => {
            let mut raw = Vec::new();
            io::stdin().take(262145).read_to_end(&mut raw)?;
            if raw.len() > 262144 {
                return Ok(json!({}));
            }
            let input = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            hooks::handle(&home, actor, host.as_deref(), &input)
        }
        Command::Supervise { id } => {
            operator_only(actor)?;
            processes::supervise(&home, &id)?;
            Ok(Value::Null)
        }
        Command::Guard { id, pid, identity } => {
            operator_only(actor)?;
            processes::guard(&home, &id, pid, &identity)?;
            Ok(Value::Null)
        }
    }
}
fn error(err: anyhow::Error, structured: bool, debug: bool) -> ExitCode {
    let mut hint = "";
    let code = if let Some(e) = err.downcast_ref::<Fault>() {
        e.code
    } else if err
        .downcast_ref::<io::Error>()
        .is_some_and(|e| e.kind() == io::ErrorKind::PermissionDenied)
    {
        hint = "If approval is needed, request this operation through the current host or return it to the owner.";
        "permission_denied"
    } else if err.is::<serde_json::Error>() {
        "invalid_json"
    } else {
        "operation_failed"
    };
    let message = if debug {
        format!("{err:#}")
    } else {
        err.to_string()
    };
    if structured {
        println!(
            "{}",
            json!({"ok":false,"error":{"message":message,"code":code,"hint":hint}})
        );
    } else {
        eprintln!("{message} {hint}");
    }
    ExitCode::from(2)
}
fn main() -> ExitCode {
    if env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--version")) {
        println!("{}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    let parsed = Cli::command().try_get_matches().and_then(|mut matches| {
        let title = presentation::title(&matches);
        Cli::from_arg_matches_mut(&mut matches).map(|cli| (cli, title))
    });
    let (cli, title) = match parsed {
        Ok(v) => v,
        Err(e) if e.exit_code() == 0 => {
            let _ = e.print();
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            return error(
                fail("invalid_arguments", e.to_string()),
                env::args_os().any(|s| s == "--json"),
                false,
            );
        }
    };
    let (structured, debug, plain) = (cli.json, cli.debug, cli.plain);
    let hook = matches!(cli.command, Command::Hook { .. });
    match execute(cli) {
        Ok(output) => {
            if hook {
                println!("{output}");
            } else if structured {
                println!("{}", json!({"ok":true,"data":output}));
            } else if !output.is_null() {
                presentation::print(&title, &output, plain);
            }
            ExitCode::SUCCESS
        }
        Err(_) if hook => {
            eprintln!("Harness notification unavailable. Inspect harness doctor or run status.");
            println!("{{}}");
            ExitCode::SUCCESS
        }
        Err(e) => error(e, structured, debug),
    }
}
