//! Bounded, read-only app-server exchange. Never start a session or forward
//! host responses, hook commands, warnings or stderr to the report.
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::{
    env,
    io::{BufRead, BufReader, Read, Write},
    os::unix::process::CommandExt,
    path::Path,
    process::{ChildStdin, ChildStdout, Command, Stdio},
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

pub fn list(program: &Path) -> Result<Vec<Value>, &'static str> {
    const FAILED: &str =
        "Codex did not return a usable hook list. Check CLI compatibility and /hooks.";
    let mut child = Command::new(program)
        .args(["app-server", "--stdio"])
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
    let deadline = Instant::now() + Duration::from_secs(3);
    let timed_out = match receive.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
        Ok(Ok(hooks)) => {
            while Instant::now() < deadline {
                if let Ok(Some(status)) = child.try_wait() {
                    return status.success().then_some(hooks).ok_or(FAILED);
                }
                thread::sleep(Duration::from_millis(10));
            }
            true
        }
        Err(mpsc::RecvTimeoutError::Timeout) => true,
        _ => false,
    };
    // SAFETY: process_group(0) made this unreaped child the leader of a new
    // group. Stop wrappers and their children even if they kept a pipe open.
    if unsafe { libc::killpg(child.id() as i32, libc::SIGKILL) } < 0 {
        let _ = child.kill();
    }
    let _ = child.wait();
    if timed_out {
        Err("Codex hook inspection timed out. Check /hooks and retry.")
    } else {
        Err(FAILED)
    }
}
