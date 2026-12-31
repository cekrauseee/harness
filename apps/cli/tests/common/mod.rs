//! Every integration test gets its own project, data root and inert provider commands.
// Each integration test is a different crate and uses a different subset of these helpers.
#![allow(dead_code)]

use serde_json::{Value, json};
use std::{
    fs,
    os::unix::fs::symlink,
    path::PathBuf,
    process::Command,
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};
use tempfile::TempDir;

pub struct Fixture {
    _temp: TempDir,
    pub base: PathBuf,
    pub root: PathBuf,
    pub project: PathBuf,
    mode: Mutex<String>,
    runs: Mutex<Vec<String>>,
}

impl Fixture {
    pub fn new() -> Self {
        let temp = tempfile::Builder::new()
            .prefix("harness test ")
            .tempdir()
            .unwrap();
        let base = temp.path().canonicalize().unwrap();
        let f = Self {
            _temp: temp,
            root: base.join("data"),
            project: base.join("project"),
            base,
            mode: Mutex::new("reply".into()),
            runs: Mutex::new(Vec::new()),
        };
        fs::create_dir(&f.project).unwrap();
        fs::create_dir(f.base.join("bin")).unwrap();
        #[cfg(feature = "fixtures")]
        let provider = env!("CARGO_BIN_EXE_harness-fixture");
        #[cfg(not(feature = "fixtures"))]
        let provider = "/usr/bin/false";
        for name in ["codex", "claude"] {
            symlink(provider, f.base.join("bin").join(name)).unwrap();
        }
        f.call(&["setup"]);
        f.call(&["environment", "ensure", "app", "--title", "Application"]);
        f.call(&[
            "--environment",
            "app",
            "resource",
            "add",
            "source",
            "--location",
            f.project.to_str().unwrap(),
        ]);
        f.call(&[
            "--environment",
            "app",
            "work",
            "create",
            "feature",
            "--title",
            "Feature",
            "--purpose",
            "Deliver the feature.",
        ]);
        f
    }

    pub fn program(&self, executable: &str) -> Command {
        let mut command = Command::new(executable);
        command
            .env_clear()
            .current_dir(&self.project)
            .env("HOME", &self.base)
            .env("HARNESS_ROOT", &self.root)
            .env("HARNESS_FIXTURE_CLI", env!("CARGO_BIN_EXE_harness"))
            .env("HARNESS_FIXTURE_MODE", self.mode.lock().unwrap().as_str())
            .env("PATH", format!("{}/bin:/usr/bin:/bin", self.base.display()));
        command
    }

    pub fn raw(&self) -> Command {
        self.program(env!("CARGO_BIN_EXE_harness"))
    }

    pub fn command(&self) -> Command {
        let mut command = self.raw();
        command.arg("--json");
        command
    }

    pub fn response(command: &mut Command) -> Value {
        let result = command.output().unwrap();
        let err = String::from_utf8_lossy(&result.stderr);
        let value: Value = serde_json::from_slice(&result.stdout).unwrap_or_else(|e| {
            panic!(
                "Expected JSON for {:?}, {e}\n{}\n{err}",
                command.get_args(),
                String::from_utf8_lossy(&result.stdout)
            )
        });
        let code = if value["ok"].as_bool().expect("ok flag") {
            0
        } else {
            2
        };
        assert_eq!(result.status.code(), Some(code), "{value}\n{err}");
        value
    }

    pub fn execute(command: &mut Command) -> Value {
        let mut result = Self::response(command);
        assert_eq!(result["ok"], true, "{result}");
        result["data"].take()
    }

    pub fn reject(command: &mut Command) -> Value {
        let mut result = Self::response(command);
        assert_eq!(result["ok"], false, "{result}");
        result["error"].take()
    }

    pub fn call(&self, args: &[&str]) -> Value {
        Self::execute(self.command().args(args))
    }

    pub fn error(&self, args: &[&str]) -> Value {
        Self::reject(self.command().args(args))
    }

    pub fn file(&self, name: &str, contents: impl Into<Value>) -> String {
        let path = self.base.join(name);
        let contents = match contents.into() {
            Value::String(raw) => raw,
            value => value.to_string(),
        };
        fs::write(&path, contents).unwrap();
        path.to_str().unwrap().to_owned()
    }

    pub fn limits(&self, overrides: Value) {
        let mut limits = json!({"seconds":30,"attempt_seconds":5,"concurrency":2,"max_attempts":12,"max_rounds":3});
        for (key, value) in overrides.as_object().unwrap() {
            limits[key] = value.clone();
        }
        self.call(&[
            "config",
            "limits",
            "--file",
            &self.file("limits.json", limits),
        ]);
    }

    #[cfg(feature = "fixtures")]
    pub fn start(&self, mode: &str) -> String {
        self.start_with(mode, &[])
    }

    #[cfg(feature = "fixtures")]
    pub fn start_with(&self, mode: &str, options: &[&str]) -> String {
        *self.mode.lock().unwrap() = mode.into();
        let mut cmd = self.command();
        cmd.args([
            "--environment",
            "app",
            "--work",
            "feature",
            "run",
            "start",
            "--resource",
            "source",
        ]);
        if !options.contains(&"--file") && !options.contains(&"--text") {
            cmd.args([
                "--file",
                &self.file("brief.md", "Complete the assigned scope."),
            ]);
        }
        if !options.contains(&"--workflow") {
            for (flag, default) in [
                ("--provider", "codex"),
                ("--model", "fixture-model"),
                ("--effort", "medium"),
                (
                    "--reason",
                    "This fixture can verify the assigned observable behavior.",
                ),
            ] {
                if !options.contains(&flag) {
                    cmd.args([flag, default]);
                }
            }
        }
        if !options.contains(&"--autonomous") && !options.contains(&"--authorization") {
            cmd.args(["--authorization", "The user requested this execution."]);
        }
        if options.contains(&"--ephemeral") {
            cmd.env("HARNESS_FIXTURE_EPHEMERAL", "1");
        }
        let key = Self::execute(cmd.args(options))["run"]
            .as_str()
            .unwrap()
            .to_owned();
        self.runs.lock().unwrap().push(key.clone());
        key
    }

    pub fn wait(&self, run: &str, predicate: impl Fn(&Value) -> bool) -> Value {
        self.wait_for(run, 15, predicate)
    }

    pub fn wait_for(&self, run: &str, seconds: u64, predicate: impl Fn(&Value) -> bool) -> Value {
        let deadline = Instant::now() + Duration::from_secs(seconds);
        loop {
            let state = self.call(&["run", "status", run]);
            if predicate(&state) {
                return state;
            }
            assert_ne!(
                state["state"], "interrupted",
                "Unexpected interruption: {state}"
            );
            assert!(
                Instant::now() < deadline,
                "Run did not reach expected state after {seconds}s\n{state}"
            );
            thread::sleep(Duration::from_millis(60));
        }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let ids = self.runs.get_mut().unwrap();
        if ids.is_empty() {
            return;
        }
        for id in std::mem::take(ids) {
            let _ = self.command().args(["run", "stop", &id]).output();
        }
        if let Ok(db) = rusqlite::Connection::open(self.root.join("state.sqlite")) {
            let end = Instant::now() + Duration::from_secs(6);
            while Instant::now() < end
                && matches!(
                    db.query_row(
                        "SELECT 1 FROM runs WHERE supervisor_pid IS NOT NULL LIMIT 1",
                        [],
                        |_| Ok(())
                    ),
                    Ok(())
                )
            {
                thread::sleep(Duration::from_millis(50));
            }
        }
    }
}

pub fn text(value: &Value) -> &str {
    value.as_str().unwrap()
}
pub fn items(value: &Value) -> &[Value] {
    value.as_array().unwrap()
}
