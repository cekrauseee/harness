//! Keep local definitions, host discovery and historical callback evidence separate.
use super::{codex, codex_commands, is_executable, package};
use crate::{Home, files, hooks};
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

fn definitions(path: &Path) -> Option<Value> {
    if !path.try_exists().ok()? {
        return Some(json!({}));
    }
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > 1024 * 1024 {
        return None;
    }
    let mut file = files::read_json(path).ok()?;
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
    let custom_home = env::var_os("CODEX_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    let (command, launcher, source, file, listed) = if host == "codex" {
        let dir = custom_home
            .clone()
            .or_else(|| files::absolute(Path::new("~/.codex")).ok());
        let file = dir
            .as_ref()
            .and_then(|d| definitions(&d.join("hooks.json")));
        let list = if let Some(dir) = dir.as_deref().filter(|d| d.is_dir()) {
            program
                .ok_or("Codex CLI missing on PATH. Inspect /hooks in the host.")
                .and_then(|cli| codex::list(cli, dir))
        } else {
            Err(
                "Codex home missing or inaccessible. Check HOME and CODEX_HOME. Native inspection skipped.",
            )
        };
        (
            codex_commands(home).1,
            home.root.join("bin/harness"),
            if custom_home.is_some() {
                "$CODEX_HOME/hooks.json"
            } else {
                "~/.codex/hooks.json"
            },
            file,
            list,
        )
    } else {
        (
            r#""${CLAUDE_PLUGIN_ROOT}/bin/harness" hook --host claude"#.into(),
            package().join("bin/harness"),
            "hooks/claude.json",
            definitions(&package().join("hooks/claude.json")),
            Err(
                "Only bundled definitions are available. Check the installed plugin and hooks in Claude Code.",
            ),
        )
    };
    let executable = is_executable(&launcher);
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
        let action = if host == "claude" && (!executable || defined != Some(true)) {
            "Check the installed Claude plugin. Reinstall it to restore missing bundled files."
        } else if !executable {
            "Check launcher permissions. For a missing launcher, run the installed plugin's setup without --host."
        } else if host == "codex"
            && defined == Some(false)
            && matches!(registration, "missing" | "unknown")
        {
            match custom_home.as_deref() {
                Some(path) if path.ends_with(".codex") => {
                    "Confirm CODEX_HOME. To target this .codex directory, pass its parent as --host-home to setup --host codex."
                }
                Some(_) => {
                    "Check $CODEX_HOME/hooks.json and /hooks. Setup targets a .codex directory and ignores CODEX_HOME."
                }
                None => {
                    "Check the Harness root and default Codex home before running setup --host codex."
                }
            }
        } else if listed.is_err() {
            "Verify registration, enablement and trust in the host."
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
        "host":host, "definition_source":source, "launcher_executable":executable, "events":events,
        "inspection":listed.err().unwrap_or("Codex hooks/list for the current directory."),
        "scope":"Ordinary callbacks can be old or manual. They do not establish current trust, instruction delivery or model compliance."
    })
}
