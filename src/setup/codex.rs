//! Bounded app-server discovery. Never start a session or forward
//! host responses, hook commands, warnings or stderr to the report.
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{BufRead, BufReader, Read, Write},
    os::unix::{fs::PermissionsExt, process::CommandExt},
    path::Path,
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

fn exchange(mut input: ChildStdin, output: ChildStdout) -> Result<Vec<Value>> {
    let cwd = env::current_dir()?;
    let cwd = cwd.to_str().ok_or_else(|| anyhow::anyhow!("Invalid cwd"))?;
    let mut lines = BufReader::new(output.take(1024 * 1024)).lines();
    let mut response = |id: u8| -> Result<Value> {
        for line in lines.by_ref() {
            let mut reply: Value = serde_json::from_str(&line?)?;
            if reply["method"].is_string() && reply.get("id").is_none() {
                continue; // Notifications can be interleaved with responses.
            }
            ensure!(
                reply["id"] == id
                    && reply["result"].is_object()
                    && reply.get("method").is_none()
                    && reply.get("error").is_none()
            );
            return Ok(reply["result"].take());
        }
        anyhow::bail!("Missing reply")
    };
    let client = json!({"name":"harness","version":env!("CARGO_PKG_VERSION")});
    writeln!(
        input,
        "{}",
        json!({"method":"initialize","id":1,"params":{"clientInfo":client}})
    )?;
    response(1)?;
    writeln!(input, "{}", json!({"method":"initialized"}))?;
    writeln!(
        input,
        "{}",
        json!({"method":"hooks/list","id":2,"params":{"cwds":[cwd]}})
    )?;
    let mut result = response(2)?;
    let data = &mut result["data"];
    ensure!(data.as_array().is_some_and(|rows| rows.len() == 1));
    let row = &mut data[0];
    ensure!(
        row["cwd"] == cwd
            && row
                .get("errors")
                .is_none_or(|v| v.as_array().is_some_and(Vec::is_empty))
    );
    let Value::Array(hooks) = row["hooks"].take() else {
        anyhow::bail!("Missing hooks")
    };
    ensure!(
        hooks
            .iter()
            .all(|h| h["eventName"].is_string() && h["source"].is_string())
    );
    Ok(hooks)
}

const TIMEOUT: &str = "Codex hook inspection timed out. Check /hooks and retry.";
const STORAGE: &str = "Cannot prepare temporary Codex storage. Check /hooks in the host.";

fn stop(mut child: Child) {
    // SAFETY: process_group(0) made this unreaped child the leader of a new
    // group. Stop wrappers and their children even if they kept a pipe open.
    if unsafe { libc::killpg(child.id() as i32, libc::SIGKILL) } < 0 {
        let _ = child.kill();
    }
    let _ = child.wait();
}

fn finish(mut child: Child, deadline: Instant, failed: &'static str) -> Result<(), &'static str> {
    while Instant::now() < deadline {
        if let Ok(Some(status)) = child.try_wait() {
            return status.success().then_some(()).ok_or(failed);
        }
        thread::sleep(Duration::from_millis(10));
    }
    stop(child);
    Err(TIMEOUT)
}

// A new Codex database triggers history indexing before initialize. Let Codex
// prepare it in an empty profile and directory, inheriting only PATH.
// Closed stdin requests shutdown after startup.
fn prepare_storage(program: &Path, dir: &Path, deadline: Instant) -> Result<(), &'static str> {
    let child = Command::new(program)
        .args(["app-server", "--stdio", "--disable", "plugins"])
        .env_clear()
        .env("PATH", env::var_os("PATH").unwrap_or_default())
        .env("HOME", dir)
        .env("CODEX_HOME", dir)
        .env("CODEX_SQLITE_HOME", dir)
        .env("TMPDIR", dir)
        .current_dir(dir)
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| STORAGE)?;
    finish(child, deadline, STORAGE)?;
    let initialized = fs::read_dir(dir)
        .map_err(|_| STORAGE)?
        .flatten()
        .any(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            name.starts_with("state_") && name.ends_with(".sqlite") && entry.path().is_file()
        });
    initialized.then_some(()).ok_or(STORAGE)
}

pub fn list(program: &Path, home: &Path) -> Result<Vec<Value>, &'static str> {
    const FAILED: &str =
        "Codex did not return a usable hook list. Check CLI compatibility and /hooks.";
    let deadline = Instant::now() + Duration::from_secs(3);
    let program = std::path::absolute(program).map_err(|_| FAILED)?;
    let scratch = tempfile::Builder::new()
        .prefix("harness-doctor-")
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .map_err(|_| STORAGE)?;
    let dir = scratch.path().canonicalize().map_err(|_| STORAGE)?;
    let storage = dir.to_str().ok_or(STORAGE)?;
    // Check only directory existence. Never enumerate the user's history.
    if ["sessions", "archived_sessions"]
        .iter()
        .any(|name| home.join(name).try_exists().unwrap_or(true))
    {
        prepare_storage(&program, &dir, deadline)?;
    }
    // Keep the real CODEX_HOME and cwd for path-bound discovery and trust.
    // Configured sqlite_home takes precedence over CODEX_SQLITE_HOME.
    let mut child = Command::new(program)
        .args(["app-server", "--stdio", "--log-dir", storage, "--config"])
        .arg(format!("sqlite_home={}", toml_edit::value(storage)))
        .env("CODEX_SQLITE_HOME", storage)
        .env("TMPDIR", storage)
        .process_group(0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Cannot start Codex. Check the CLI on PATH and /hooks.")?;
    let input = child.stdin.take().unwrap();
    let output = child.stdout.take().unwrap();
    let (send, receive) = mpsc::channel();
    // Keep both reads and writes off the waiting thread. Closing stdin after
    // the reply lets the native server shut down normally.
    let _ = thread::Builder::new().spawn(move || {
        let _ = send.send(exchange(input, output));
    });
    match receive.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
        Ok(Ok(hooks)) => {
            finish(child, deadline, FAILED)?;
            Ok(hooks)
        }
        Err(mpsc::RecvTimeoutError::Timeout) => {
            stop(child);
            Err(TIMEOUT)
        }
        _ => {
            stop(child);
            Err(FAILED)
        }
    }
}
