//! Keep local definitions, host discovery and historical callback evidence separate.
use super::{codex, codex_commands, is_executable, package};
use crate::{Home, files, hooks};
use serde_json::{Value, json};
use std::{env, fs, path::Path};

fn definitions(host: &str) -> Option<Value> {
    let path = if host == "codex" {
        env::var_os("CODEX_HOME")
            .map(Into::into)
            .or_else(|| files::absolute(Path::new("~/.codex")).ok())?
            .join("hooks.json")
    } else {
        package().join("hooks/claude.json")
    };
    if !path.try_exists().ok()? {
        return Some(json!({}));
    }
    let meta = fs::metadata(&path).ok()?;
    if !meta.is_file() || meta.len() > 1024 * 1024 {
        return None;
    }
    let mut file = files::read_json(&path).ok()?;
    file["hooks"].is_object().then(|| file["hooks"].take())
}

fn definition(file: Option<&Value>, event: &str, command: &str) -> Option<bool> {
    let Some(groups) = file?.get(event) else {
        return Some(false);
    };
    for group in groups.as_array()? {
        if group["hooks"]
            .as_array()?
            .iter()
            .any(|h| h["type"] == "command" && h["command"] == command)
        {
            return Some(true);
        }
    }
    Some(false)
}

pub fn inspect(home: &Home, host: &str, program: Option<&Path>) -> Value {
    let (command, launcher, listed) = if host == "codex" {
        (
            codex_commands(home).1,
            home.root.join("bin/harness"),
            program
                .ok_or("Codex CLI missing on PATH. Inspect /hooks in the host.")
                .and_then(codex::list),
        )
    } else {
        (
            r#""${CLAUDE_PLUGIN_ROOT}/bin/harness" hook --host claude"#.into(),
            package().join("bin/harness"),
            Err(
                "Only bundled definitions are available. Check the installed plugin and hooks in Claude Code.",
            ),
        )
    };
    let executable = is_executable(&launcher);
    let file = definitions(host);
    let mut events = json!({});
    for (event, native) in [
        ("SessionStart", "sessionStart"),
        ("PostToolUse", "postToolUse"),
        ("PostToolUseFailure", "postToolUseFailure"),
    ] {
        if host == "codex" && event == "PostToolUseFailure" {
            continue;
        }
        let defined = definition(file.as_ref(), event, &command);
        let matches: Vec<_> = listed
            .iter()
            .flatten()
            .filter(|h| {
                h["eventName"] == native
                    && h["source"] == "user"
                    && h["command"] == command
                    && h.get("handlerType").is_none_or(|kind| kind == "command")
            })
            .collect();
        let (registration, enabled, trust) = match matches.as_slice() {
            [] if listed.is_err() => ("unknown", None, "unknown"),
            [] => ("missing", None, "unknown"),
            [h] => (
                "listed",
                h["enabled"].as_bool(),
                h["trustStatus"]
                    .as_str()
                    .filter(|&status| {
                        matches!(status, "managed" | "trusted" | "modified" | "untrusted")
                    })
                    .unwrap_or("unknown"),
            ),
            _ => ("multiple", None, "unknown"),
        };
        let last = hooks::last_callback(home, host, event);
        let action = if !executable {
            "Launcher missing or not executable. Check the installation and rerun setup."
        } else if host == "claude" && defined != Some(true) {
            "Check the bundled hook definitions and reinstall the plugin if needed."
        } else if listed.is_err() {
            "Verify registration, enablement and trust in the host."
        } else if registration == "missing" && defined == Some(false) {
            "Check the Harness root and Codex home, then rerun setup --host codex."
        } else if registration != "listed" {
            "Review the user hook definitions and discovery in /hooks."
        } else if enabled == Some(false) {
            "Check the disabled hook and its trust in /hooks."
        } else if matches!(trust, "modified" | "untrusted") {
            "Review the exact command and decide whether to trust it in /hooks."
        } else if enabled.is_none() || trust == "unknown" {
            "Verify enablement and trust in /hooks."
        } else if last
            .as_ref()
            .is_some_and(|v| v["version"] != env!("CARGO_PKG_VERSION"))
        {
            "The last callback used another Harness version. Check the launcher and reopen the session."
        } else {
            "Open a new session, use a tool and check for a newer callback."
        };
        events[event] = json!({
            "defined":defined, "registration":registration, "enabled":enabled, "trust":trust,
            "callback":if last.is_some() {"observed"} else {"unknown"}, "last_callback":last, "action":action
        });
    }
    json!({
        "host":host, "launcher_executable":executable, "events":events,
        "inspection":listed.err().unwrap_or("Codex hooks/list for the current directory."),
        "scope":"Ordinary callbacks can be old or manual. They do not establish current trust, instruction delivery or model compliance."
    })
}
