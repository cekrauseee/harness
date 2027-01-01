//! Host diagnostics use disposable homes and an inert app-server, never a model.
mod common;

use common::{Fixture, text};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::Stdio,
    time::{Duration, Instant},
};

const CODEX: &[&str] = &["doctor", "--host", "codex"];
const CLAUDE: &[&str] = &["doctor", "--host", "claude"];

fn server(f: &Fixture, body: &str) {
    server_with_bootstrap(f, "exit 1", body);
}

fn server_with_bootstrap(f: &Fixture, bootstrap: &str, body: &str) {
    let path = f.base.join("bin/codex");
    fs::remove_file(&path).unwrap(); // Replace the fixture symlink, never its target.
    let script = format!(
        r#"#!/bin/sh
set -eu
if test "$*" = 'app-server --stdio --disable plugins'; then
    printf '%s' "$PWD" > "${{0%/*}}/../bootstrap"
    test "$HOME" = "$PWD"
    test "$CODEX_HOME" = "$PWD"
    test "$CODEX_SQLITE_HOME" = "$PWD"
    test -z "${{HARNESS_ROOT-}}"
    test ! -e "$HOME/config.toml"
    if IFS= read -r message; then exit 1; fi
    {bootstrap}
    exit 0
fi
: > "$HOME/started"
test "$1 $2" = 'app-server --stdio'
test "$3" = '--log-dir'
test "$4" = "$CODEX_SQLITE_HOME"
test "$5" = '--config'
test "$#" = 6
test "$TMPDIR" = "$CODEX_SQLITE_HOME"
printf '%s' "$6" > "$HOME/override"
printf '%s' "$CODEX_SQLITE_HOME" > "$HOME/storage"
printf '%s' "${{CODEX_HOME-}}" > "$HOME/native-home"
: > "$CODEX_SQLITE_HOME/state_5.sqlite"
echo PRIVATE >&2
IFS= read -r init
echo '{{"id":1,"result":{{}}}}'
IFS= read -r initialized
IFS= read -r list
printf '%s\n' "$init" "$initialized" "$list" > "$HOME/requests"
echo '{{"method":"notice","params":"PRIVATE"}}'
{body}
"#
    );
    fs::write(&path, script).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

fn reply(f: &Fixture, hooks: Value) {
    let row = json!({"cwd":f.project,"hooks":hooks,"warnings":[],"errors":[]});
    let response = json!({"id":2,"result":{"data":[row]}});
    f.file("reply", format!("{response}\n"));
}

fn command(f: &Fixture) -> Value {
    f.call(&["setup", "--host", "codex"]);
    let file: Value =
        serde_json::from_slice(&fs::read(f.base.join(".codex/hooks.json")).unwrap()).unwrap();
    file["hooks"]["SessionStart"][0]["hooks"][0]["command"].clone()
}

fn hook(f: &Fixture, host: &str, event: &str, env: &[(&str, &str)]) -> Value {
    let mut child = f
        .raw()
        .args(["hook", "--host", host])
        .envs(env.iter().copied())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let payload = json!({"hook_event_name":event, "session_id":"PRIVATE", "tool_name":"Read",
        "tool_input":{"text":"PRIVATE"}, "transcript_path":"PRIVATE", "cwd":f.project});
    writeln!(child.stdin.take().unwrap(), "{payload}").unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn prerequisites_do_not_start_providers_and_bundles_do_not_imply_registration() {
    let f = Fixture::new();
    server(&f, "exit 1");
    let root = f.base.join("unprepared");
    let status = Fixture::execute(f.command().env("HARNESS_ROOT", &root).arg("doctor"));
    assert_eq!(status["prepared"], false);
    assert_eq!(status["providers"]["codex"]["available"], true);
    assert!(status.get("hooks").is_none());
    assert!(!root.exists());

    let missing = f.call(CODEX);
    let start = &missing["hooks"]["events"]["SessionStart"];
    assert_eq!(start["defined"], false);
    assert_eq!(start["registration"], "unknown");
    assert_eq!(start["trust"], "unknown");
    assert!(!f.base.join(".codex").exists());
    assert!(!f.base.join("started").exists());

    assert_eq!(hook(&f, "claude", "PostToolUseFailure", &[]), json!({}));
    let report = f.call(CLAUDE);
    let events = &report["hooks"]["events"];
    for event in ["SessionStart", "PostToolUse", "PostToolUseFailure"] {
        assert_eq!(events[event]["defined"], true);
        assert_eq!(events[event]["registration"], "unknown");
        assert_eq!(events[event]["trust"], "unknown");
        assert!(events[event]["enabled"].is_null());
    }
    assert_eq!(events["SessionStart"]["callback"], "unknown");
    assert_eq!(events["PostToolUseFailure"]["callback"], "observed");
    let broken = Fixture::execute(f.command().env("HARNESS_PLUGIN_ROOT", &root).args(CLAUDE));
    let action = text(&broken["hooks"]["events"]["SessionStart"]["action"]);
    assert!(action.contains("Reinstall") && !action.contains("setup"));
    assert!(!f.base.join("started").exists());
}

#[test]
fn scratch_storage_preserves_native_home_and_overrides_configured_sqlite() {
    let f = Fixture::new();
    let native = f.base.join("alternate").join(".codex");
    fs::create_dir_all(native.join("sessions")).unwrap();
    let configured = f.base.join("native storage");
    let config = format!(
        "sqlite_home = {}",
        toml_edit::value(configured.to_str().unwrap())
    );
    fs::write(native.join("config.toml"), &config).unwrap();
    server_with_bootstrap(
        &f,
        ": > state_123.sqlite",
        "test -f \"$CODEX_SQLITE_HOME/state_123.sqlite\"; cat \"$HOME/reply\"",
    );
    reply(&f, json!([]));
    let report = Fixture::execute(
        f.command()
            .env("CODEX_HOME", &native)
            .env("CODEX_SQLITE_HOME", &configured)
            .env("TMPDIR", &f.base)
            .args(CODEX),
    );
    let start = &report["hooks"]["events"]["SessionStart"];
    assert_eq!(start["registration"], "missing");
    assert!(text(&start["action"]).contains("--host-home"));
    assert_eq!(
        fs::read_to_string(f.base.join("native-home")).unwrap(),
        native.to_str().unwrap()
    );
    let storage = fs::read_to_string(f.base.join("storage")).unwrap();
    assert_eq!(
        fs::read_to_string(f.base.join("bootstrap")).unwrap(),
        storage
    );
    let arg = fs::read_to_string(f.base.join("override"))
        .unwrap()
        .parse::<toml_edit::DocumentMut>()
        .unwrap();
    assert_eq!(arg["sqlite_home"].as_str(), Some(storage.as_str()));
    let scratch = PathBuf::from(storage);
    assert_ne!(scratch, configured);
    assert!(!scratch.exists() && !configured.exists());
    assert_eq!(
        fs::read_to_string(native.join("config.toml")).unwrap(),
        config
    );
    assert!(!f.base.join(".codex").exists());
}

#[test]
fn failed_preparation_cleans_up_without_opening_the_active_profile() {
    let f = Fixture::new();
    command(&f);
    fs::create_dir(f.base.join(".codex/archived_sessions")).unwrap();
    for response in [": > state_123.sqlite; exit 1", "exit 0"] {
        server_with_bootstrap(&f, response, "exit 1");
        let report = f.call(CODEX);
        let event = &report["hooks"]["events"]["SessionStart"];
        assert_eq!(event["defined"], true);
        assert_eq!(event["registration"], "unknown");
        assert_eq!(event["trust"], "unknown");
        assert!(!f.base.join("started").exists());
        let scratch = fs::read_to_string(f.base.join("bootstrap")).unwrap();
        assert!(!PathBuf::from(scratch).exists());
    }
}

#[test]
fn custom_codex_home_never_recommends_repairing_another_installation() {
    let f = Fixture::new();
    command(&f);
    server(&f, "cat \"$HOME/reply\"");
    let native = f.base.join("custom");
    let check = || Fixture::execute(f.command().env("CODEX_HOME", &native).args(CODEX));
    let missing = check();
    assert_eq!(missing["hooks"]["events"]["SessionStart"]["defined"], false);
    assert!(!native.exists() && !f.base.join("started").exists());
    fs::create_dir(&native).unwrap();
    reply(&f, json!([]));
    let report = check();
    assert!(!f.base.join("bootstrap").exists());
    assert_eq!(
        report["hooks"]["definition_source"],
        "$CODEX_HOME/hooks.json"
    );
    let start = &report["hooks"]["events"]["SessionStart"];
    assert_eq!(start["defined"], false);
    assert_eq!(start["registration"], "missing");
    assert!(text(&start["action"]).contains("CODEX_HOME"));
    assert!(!text(&start["action"]).contains("setup --host codex"));
}

#[test]
fn enabled_modified_hooks_remain_distinct_from_stored_definitions_and_callbacks() {
    let f = Fixture::new();
    let cmd = command(&f);
    let path = f.base.join(".codex/hooks.json");
    let before = fs::read(&path).unwrap();
    let context = hook(&f, "codex", "SessionStart", &[]);
    assert_eq!(
        context["hookSpecificOutput"]["hookEventName"],
        "SessionStart"
    );
    server(&f, "cat \"$HOME/reply\"");
    reply(
        &f,
        json!([
            {"source":"project","eventName":"sessionStart","command":cmd,"enabled":true,"trustStatus":"trusted"},
            {"source":"user","eventName":"sessionStart","command":format!("{} PRIVATE", text(&cmd)),"enabled":true,"trustStatus":"trusted"},
            {"source":"user","eventName":"sessionStart","command":cmd,"enabled":true,"trustStatus":"modified","currentHash":"PRIVATE"},
            {"source":"user","eventName":"postToolUse","command":cmd,"enabled":false,"trustStatus":"trusted"}
        ]),
    );
    let out = f.command().args(CODEX).output().unwrap();
    assert!(out.status.success() && out.stderr.is_empty());
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(!report.to_string().contains("PRIVATE"));
    let events = &report["data"]["hooks"]["events"];
    let start = &events["SessionStart"];
    assert_eq!(start["defined"], true);
    assert_eq!(start["registration"], "listed");
    assert_eq!(start["enabled"], true);
    assert_eq!(start["trust"], "modified");
    assert!(text(&start["action"]).contains("/hooks"));
    assert_eq!(start["callback"], "observed");
    assert_eq!(start["last_callback"]["version"], env!("CARGO_PKG_VERSION"));
    chrono::DateTime::parse_from_rfc3339(text(&start["last_callback"]["at"])).unwrap();
    assert_eq!(events["PostToolUse"]["enabled"], false);
    assert_eq!(events["PostToolUse"]["trust"], "trusted");
    assert!(events["PostToolUse"]["last_callback"].is_null());
    assert_eq!(fs::read(path).unwrap(), before);

    let requests: Vec<Value> = fs::read_to_string(f.base.join("requests"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(requests.len(), 3);
    assert_eq!(requests[0]["method"], "initialize");
    assert_eq!(requests[1]["method"], "initialized");
    assert_eq!(requests[2]["method"], "hooks/list");
    assert_eq!(requests[2]["params"], json!({"cwds":[f.project]}));
}

#[test]
fn missing_duplicate_and_unrecognized_hooks_are_not_approved() {
    let f = Fixture::new();
    let cmd = command(&f);
    server(&f, "cat \"$HOME/reply\"");
    let hook = json!({"source":"user","eventName":"sessionStart","command":cmd,"enabled":true,"trustStatus":"trusted"});
    reply(
        &f,
        json!([hook,hook,{"source":"plugin","eventName":"postToolUse","command":cmd}]),
    );
    let report = f.call(CODEX);
    let events = &report["hooks"]["events"];
    assert_eq!(events["SessionStart"]["registration"], "multiple");
    assert_eq!(events["SessionStart"]["trust"], "unknown");
    assert_eq!(events["PostToolUse"]["defined"], true);
    assert_eq!(events["PostToolUse"]["registration"], "missing");

    fs::remove_file(f.root.join("bin/harness")).unwrap();
    reply(
        &f,
        json!([{"source":"user","eventName":"sessionStart","command":cmd,"enabled":"yes","trustStatus":"PRIVATE"}]),
    );
    let report = f.call(CODEX);
    assert_eq!(report["hooks"]["launcher_executable"], false);
    assert_eq!(
        report["hooks"]["events"]["SessionStart"]["trust"],
        "unknown"
    );
    assert!(!report.to_string().contains("PRIVATE"));
    assert!(!f.root.join("bin/harness").exists());
}

#[test]
fn unavailable_or_malformed_native_lists_stay_unknown() {
    let f = Fixture::new();
    command(&f);
    let absent = Fixture::execute(f.command().env("PATH", f.project.as_os_str()).args(CODEX));
    let event = &absent["hooks"]["events"]["SessionStart"];
    assert_eq!(event["defined"], true);
    assert_eq!(event["registration"], "unknown");
    assert_eq!(event["trust"], "unknown");
    server(&f, "cat \"$HOME/reply\"");
    for response in [
        "PRIVATE".to_string(),
        json!({"id":2,"error":{"message":"PRIVATE"}}).to_string(),
        json!({"id":2,"result":{"data":[{"cwd":"PRIVATE","hooks":[]}]}}).to_string(),
        json!({"id":2,"result":{"data":[{"cwd":f.project,"errors":["PRIVATE"],"hooks":[]}]}})
            .to_string(),
        json!({"id":2,"result":{"data":[{"cwd":f.project,"hooks":[null]}]}}).to_string(),
        format!(
            "{}{}",
            " ".repeat(1024 * 1024),
            json!({"id":2,"result":{"data":[{"cwd":f.project,"hooks":[]}]}})
        ),
    ] {
        f.file("reply", format!("{response}\n"));
        let report = f.call(CODEX);
        assert_eq!(
            report["hooks"]["events"]["SessionStart"]["registration"],
            "unknown"
        );
        assert!(!report.to_string().contains("PRIVATE"));
    }
}

#[test]
fn stuck_server_is_bounded_and_reaped() {
    let f = Fixture::new();
    command(&f);
    server(&f, "echo $$ > \"$HOME/pid\"; exec sleep 20");
    let start = Instant::now();
    let report = f.call(CODEX);
    assert!(start.elapsed() < Duration::from_secs(8));
    assert_eq!(
        report["hooks"]["events"]["PostToolUse"]["registration"],
        "unknown"
    );
    let pid = fs::read_to_string(f.base.join("pid"))
        .unwrap()
        .trim()
        .parse::<i32>()
        .unwrap();
    // SAFETY: signal zero only checks whether the fixture process exists.
    assert_eq!(unsafe { libc::kill(pid, 0) }, -1);
    let scratch = fs::read_to_string(f.base.join("storage")).unwrap();
    assert!(!PathBuf::from(scratch).exists());
}

#[test]
fn observations_are_minimal_and_fail_open() {
    let f = Fixture::new();
    let cache = f.root.join(".runtime/hooks");
    assert_eq!(hook(&f, "other", "PostToolUse", &[]), json!({}));
    assert_eq!(hook(&f, "codex", "Unknown", &[]), json!({}));
    assert_eq!(
        hook(
            &f,
            "codex",
            "SessionStart",
            &[("HARNESS_PLUGIN_ROOT", "missing")]
        ),
        json!({})
    );
    assert!(!cache.exists());
    for _ in 0..2 {
        assert_eq!(hook(&f, "codex", "PostToolUse", &[]), json!({}));
    }
    assert_eq!(fs::read_dir(&cache).unwrap().count(), 1);
    let file = cache.join("codex-PostToolUse.json");
    let entry: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    assert_eq!(entry.as_object().unwrap().len(), 2);
    assert!(entry["at"].is_number());
    assert_eq!(entry["version"], env!("CARGO_PKG_VERSION"));
    assert!(f.call(CLAUDE)["hooks"]["events"]["PostToolUse"]["last_callback"].is_null());
    fs::write(&file, "PRIVATE").unwrap();
    let report = Fixture::execute(f.command().env("PATH", &f.project).args(CODEX));
    assert_eq!(
        report["hooks"]["events"]["PostToolUse"]["callback"],
        "unknown"
    );
    fs::remove_file(file).unwrap();
    fs::remove_dir(&cache).unwrap();
    fs::write(&cache, "unwritable").unwrap();
    let start = hook(&f, "codex", "SessionStart", &[]);
    assert_eq!(start["hookSpecificOutput"]["hookEventName"], "SessionStart");
    assert_eq!(hook(&f, "codex", "PostToolUse", &[]), json!({}));
}

#[cfg(feature = "fixtures")]
#[test]
fn managed_prompts_do_not_supply_evidence_for_ordinary_sessions() {
    let f = Fixture::new();
    let run = f.start("reply");
    let state = f.wait(&run, |s| s["state"] == "waiting");
    let actor = text(&state["participants"][0]["id"]);
    let file = f.root.join(".runtime").join(&run).join("credentials.json");
    let tokens: Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
    let identity = [
        ("HARNESS_RUN", run.as_str()),
        ("HARNESS_ACTOR", actor),
        ("HARNESS_ACTOR_TOKEN", text(&tokens[actor])),
    ];
    let start = hook(&f, "codex", "SessionStart", &identity);
    assert_eq!(start["hookSpecificOutput"]["hookEventName"], "SessionStart");
    hook(&f, "codex", "PostToolUse", &identity);
    assert!(!f.root.join(".runtime/hooks").exists());
    let report = Fixture::execute(f.command().envs(identity).arg("doctor"));
    assert_eq!(report["prepared"], true);
    let denied = Fixture::reject(f.command().envs(identity).args(CODEX));
    assert_eq!(denied["code"], "scope_denied");
}
