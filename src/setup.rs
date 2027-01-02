//! Host integration edits only the settings and launcher owned by Harness.
use crate::{Home, db, fail, files, require};
use anyhow::Result;
use serde_json::{Value, json};
use std::{
    env, fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

mod codex;
mod diagnostics;

pub fn package() -> PathBuf {
    env::var_os("HARNESS_PLUGIN_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}
pub fn instructions(home: &Home) -> Result<String> {
    let text = fs::read_to_string(package().join("instructions/global.md"))?;
    Ok(format!(
        "{}\n\nHarness CLI: \x60{}\x60.\n",
        text.trim(),
        home.root.join("bin/harness").display()
    ))
}
fn quote(path: &Path) -> String {
    let s = path.to_string_lossy();
    if s.bytes()
        .all(|x| x.is_ascii_alphanumeric() || b"/_-.@%+=:,".contains(&x))
    {
        return s.into_owned();
    }
    format!("'{}'", s.replace('\'', "'\\''"))
}
fn unquote(value: &str) -> PathBuf {
    match value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')) {
        // The second apostrophe escape is Python's, in launchers from tagged releases.
        Some(quoted) => quoted.replace("'\\''", "'").replace("'\"'\"'", "'").into(),
        None => value.into(),
    }
}
fn invalid() -> anyhow::Error {
    fail(
        "invalid_integration",
        "Review the existing host settings before setup.",
    )
}
fn unmark(home: &Home, path: &Path) -> Result<()> {
    const START: &str = "<!-- Harness managed context -->";
    const END: &str = "<!-- End Harness managed context -->";
    let _lock = files::lock(&home.root, &path.to_string_lossy())?;
    if !path.try_exists()? {
        return Ok(());
    }
    let text = fs::read_to_string(path)?;
    if !text.contains(START) && !text.contains(END) {
        return Ok(());
    }
    let (head, body) = text.split_once(START).ok_or_else(invalid)?;
    let (_, tail) = body.split_once(END).ok_or_else(invalid)?;
    require(
        text.matches(START).count() == 1 && text.matches(END).count() == 1,
        "invalid_integration",
        "Malformed managed context markers.",
    )?;
    let result = format!("{head}{tail}");
    if result.trim().is_empty() {
        fs::remove_file(path)?;
    } else {
        files::write(path, result.as_bytes(), 0o600)?;
    }
    Ok(())
}
fn codex_commands(home: &Home) -> (String, String) {
    let old = format!("{} hook", quote(&home.root.join("bin/harness")));
    let command = format!("{old} --host codex");
    (old, command)
}
fn register(home: &Home, path: &Path) -> Result<()> {
    let _lock = files::lock(&home.root, &path.to_string_lossy())?;
    let (old, command) = codex_commands(home);
    let mut config = if path.try_exists()? {
        files::read_json(path)?
    } else {
        json!({})
    };
    let hooks = config
        .as_object_mut()
        .ok_or_else(invalid)?
        .entry("hooks")
        .or_insert(json!({}))
        .as_object_mut()
        .ok_or_else(invalid)?;
    for (event, timeout, status) in [
        ("SessionStart", 10, "Harness: load session context"),
        ("PostToolUse", 5, "Harness: check pending messages"),
    ] {
        let groups = hooks
            .entry(event)
            .or_insert(json!([]))
            .as_array_mut()
            .ok_or_else(invalid)?;
        let handler =
            json!({"type":"command","command":command,"timeout":timeout,"statusMessage":status});
        let mut found = false;
        for group in groups.iter_mut() {
            for h in group
                .get_mut("hooks")
                .and_then(Value::as_array_mut)
                .ok_or_else(invalid)?
            {
                if !h.is_object() {
                    return Err(invalid());
                }
                if h["type"] == "command" && (h["command"] == old || h["command"] == command) {
                    h.as_object_mut()
                        .ok_or_else(invalid)?
                        .extend(handler.as_object().unwrap().clone());
                    found = true;
                }
            }
        }
        if !found {
            groups.push(json!({"hooks":[handler]}));
        }
    }
    files::write_json(path, &config)
}
fn codex_memory(home: &Home, path: &Path) -> Result<()> {
    use toml_edit::{DocumentMut, Item, Table, value};
    let _lock = files::lock(&home.root, &path.to_string_lossy())?;
    let mut doc = if path.try_exists()? {
        fs::read_to_string(path)?
            .parse::<DocumentMut>()
            .map_err(|_| invalid())?
    } else {
        DocumentMut::new()
    };
    let table = doc
        .entry("memories")
        .or_insert(Item::Table(Table::new()))
        .as_table_like_mut()
        .ok_or_else(invalid)?;
    for key in ["generate_memories", "use_memories"] {
        table.insert(key, value(false));
    }
    files::write(path, doc.to_string().as_bytes(), 0o600)
}
/// The launcher is the only record of the active installation: the one it names.
/// Setup selects the caller. Otherwise a working selection stays, so a session
/// still running another installation cannot move it.
fn select(home: &Home, reselect: bool) -> Result<PathBuf> {
    let launcher = home.root.join("bin/harness");
    let _lock = files::lock(&home.root, "launcher")?;
    let existing = if launcher.try_exists()? {
        Some(fs::read_to_string(&launcher)?)
    } else {
        None
    };
    require(
        existing
            .as_ref()
            .is_none_or(|s| s.contains("# Harness managed launcher")),
        "path_in_use",
        "Existing launcher is not managed by Harness.",
    )?;
    if !reselect && existing.as_deref().is_some_and(usable) {
        return Ok(launcher);
    }
    let content = format!(
        "#!/bin/sh\n# Harness managed launcher\nexport HARNESS_PLUGIN_ROOT={}\nif [ -z \"$HARNESS_ROOT\" ]; then export HARNESS_ROOT={}; fi\nexec {} \"$@\"\n",
        quote(&package()),
        quote(&home.root),
        quote(&env::current_exe()?)
    );
    if existing.as_ref() != Some(&content) || !is_executable(&launcher) {
        files::write(&launcher, content.as_bytes(), 0o755)?;
    }
    Ok(launcher)
}
/// Whether what a managed launcher names is still there: its exec target and, where it
/// names one, its plugin root. Tagged releases wrote no root into their launchers.
/// Values are read between the literal text around them, since paths can hold newlines.
fn usable(launcher: &str) -> bool {
    let target = launcher
        .rsplit_once("\nexec ")
        .and_then(|(_, rest)| rest.strip_suffix(" \"$@\"\n"))
        .is_some_and(|binary| is_executable(&unquote(binary)));
    let root = launcher
        .split_once("export HARNESS_PLUGIN_ROOT=")
        .is_none_or(|(_, rest)| {
            rest.split_once("\nif [ -z ")
                .is_some_and(|(root, _)| unquote(root).join("instructions/global.md").is_file())
        });
    target && root
}
/// Storage and a working launcher for an ordinary session, without reselecting.
pub fn ensure(home: &Home) -> Result<()> {
    drop(db::connect(home)?);
    select(home, false)?;
    Ok(())
}
pub fn prepare(home: &Home, host: Option<&str>, host_home: Option<&Path>) -> Result<Value> {
    drop(db::connect(home)?);
    let launcher = select(home, true)?;
    let mut hooks = None;
    let mut integrations = Vec::new();
    if let Some(name) = host {
        let base = files::absolute(host_home.unwrap_or_else(|| Path::new("~")))?;
        if name == "codex" {
            let dir = base.join(".codex");
            let path = dir.join("hooks.json");
            register(home, &path)?;
            unmark(home, &dir.join("AGENTS.md"))?;
            codex_memory(home, &dir.join("config.toml"))?;
            integrations.push("codex.hooks");
            integrations.push("codex.memory");
            hooks = Some(path);
        } else {
            let dir = base.join(".claude");
            unmark(home, &dir.join("CLAUDE.md"))?;
            let path = dir.join("settings.json");
            let _lock = files::lock(&home.root, &path.to_string_lossy())?;
            let mut settings = if path.try_exists()? {
                files::read_json(&path)?
            } else {
                json!({})
            };
            let data = settings.as_object_mut().ok_or_else(invalid)?;
            data.insert("autoMemoryEnabled".into(), json!(false));
            let attribution = data
                .entry("attribution")
                .or_insert(json!({}))
                .as_object_mut()
                .ok_or_else(invalid)?;
            for key in ["commit", "pr"] {
                attribution.insert(key.into(), json!(""));
            }
            files::write_json(&path, &settings)?;
            integrations.extend(["claude.memory", "claude.attribution", "claude.hooks"]);
        }
    }
    Ok(
        json!({"root":home.root,"command":launcher,"integrations":integrations,"hook_file":hooks,"hooks":"Native trust remains controlled by the host."}),
    )
}
fn is_executable(path: &Path) -> bool {
    path.metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}
pub fn executable(name: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?)
        .map(|dir| dir.join(name))
        .find(|p| is_executable(p))
}
pub fn doctor(home: &Home, host: Option<&str>) -> Value {
    let codex = executable("codex");
    let mut report = json!({
        "runtime":"rust", "version":env!("CARGO_PKG_VERSION"), "platform":env::consts::OS,
        "prepared":home.root.join("config.json").is_file(), "root":home.root,
        "providers":{"codex":{"available":codex.is_some()},"claude":{"available":executable("claude").is_some()}},
        "scope":"Prepared means the local config.json exists. Inspect hooks with doctor --host codex or doctor --host claude. The host controls authentication and trust."
    });
    if let Some(host) = host {
        report["hooks"] = diagnostics::inspect(home, host, codex.as_deref());
    }
    report
}
