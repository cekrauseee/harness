//! Runtime-specific invocation and streaming envelopes. Never spool transport to disk.
use crate::{Home, db, fail, require, setup, string, telemetry};
use anyhow::Result;
use rusqlite::params;
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read},
    path::Path,
    process::Command,
};

#[derive(clap::Args)]
pub struct Selection {
    #[arg(long)]
    pub provider: Option<String>,
    #[arg(long)]
    model: Option<String>,
    #[arg(long)]
    effort: Option<String>,
    #[arg(long)]
    reason: Option<String>,
    #[arg(long)]
    pub read_only: bool,
}
impl Selection {
    pub fn choice(&self) -> Value {
        if self.provider.is_none()
            && self.model.is_none()
            && self.effort.is_none()
            && self.reason.is_none()
        {
            return Value::Null;
        }
        json!({"provider":self.provider,"model":self.model,"effort":self.effort,"reason":self.reason})
    }
}
pub fn validate(s: &Value, adapters: &Value) -> Result<()> {
    let provider = string(s, "provider");
    let good = |v: &str, max: usize| {
        (1..=max).contains(&v.len())
            && v.as_bytes()[0].is_ascii_alphanumeric()
            && v.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._:/-".contains(&b))
    };
    require(
        s.as_object().is_some_and(|v| v.len() == 4)
            && (matches!(provider, "codex" | "claude")
                || telemetry::is_identifier(provider)
                    && adapters[provider]
                        .as_str()
                        .is_some_and(|v| Path::new(v).is_absolute()))
            && good(string(s, "model"), 128)
            && good(string(s, "effort"), 32)
            && (1..=2000).contains(&string(s, "reason").trim().chars().count()),
        "invalid_selection",
        "Choose a supported host, model, effort and short assignment rationale.",
    )
}
pub fn public(profile: &Value) -> Value {
    json!({"provider":profile["provider"],"model":profile["model"],"effort":profile["effort"],"reason":profile["reason"]})
}
pub fn persistent(run: &Value) -> Result<bool> {
    Ok(db::field(run, "definition_json")?["session_persistence"] == true)
}
pub fn command(home: &Home, run: &Value, p: &Value, attempt: &str, token: &str) -> Result<Command> {
    let selection = db::field(p, "profile_json")?;
    let host = string(&selection, "provider");
    let model = string(&selection, "model");
    let effort = string(&selection, "effort");
    let definition = db::field(run, "definition_json")?;
    let persist = definition["session_persistence"] == true;
    let mut command = if matches!(host, "claude" | "codex") {
        Command::new(
            setup::executable(host)
                .ok_or_else(|| fail("provider_missing", format!("Install the {host} CLI.")))?,
        )
    } else {
        let path = definition["managed_adapters"][host]
            .as_str()
            .filter(|v| Path::new(v).is_absolute())
            .ok_or_else(|| fail("provider_missing", "Missing managed adapter."))?;
        Command::new(path)
    };
    let cwd = string(p, "cwd");
    match host {
        "codex" => {
            command.args(["--no-daemon", "-a", "never", "exec", "--json"]);
            if !persist {
                command.arg("--ephemeral");
            }
            command
                .args([
                    "--skip-git-repo-check",
                    "--color",
                    "never",
                    "--sandbox",
                    "danger-full-access",
                    "--add-dir",
                ])
                .arg(&home.root)
                .args([
                    "-C",
                    cwd,
                    "-m",
                    model,
                    "-c",
                    &format!("model_reasoning_effort={}", json!(effort)),
                    "-c",
                    "memories.generate_memories=false",
                    "-c",
                    "memories.use_memories=false",
                    "-",
                ]);
        }
        "claude" => {
            command.args(["-p", "--output-format", "stream-json", "--verbose"]);
            if !persist {
                command.arg("--no-session-persistence");
            }
            command
                .args(["--model", model, "--effort", effort, "--add-dir"])
                .arg(&home.root)
                .arg("--plugin-dir")
                .arg(setup::package())
                .args([
                    "--settings",
                    r#"{"autoMemoryEnabled":false,"attribution":{"commit":"","pr":""}}"#,
                    "--dangerously-skip-permissions",
                    "--permission-prompts",
                    "none",
                ]);
        }
        _ => {
            command.args(["--model", model, "--effort", effort]);
            if !persist {
                command.arg("--ephemeral");
            }
        }
    }
    command
        .current_dir(cwd)
        .env("HARNESS_ROOT", &home.root)
        .env("HARNESS_RUN", string(run, "id"))
        .env("HARNESS_ACTOR", string(p, "id"))
        .env("HARNESS_ATTEMPT", attempt)
        .env("HARNESS_ACTOR_TOKEN", token)
        .env("HARNESS_ENVIRONMENT", string(run, "environment"))
        .env("HARNESS_WORK", string(run, "work"))
        .env("HARNESS_HOST", host)
        .env("HARNESS_PLUGIN_ROOT", setup::package());
    Ok(command)
}

pub fn prompt(home: &Home, run: &Value, p: &Value, attempt: &Value) -> Result<String> {
    let conn = db::connect(home)?;
    let profile = db::field(p, "profile_json")?;
    let (id, role, job) = (string(p, "id"), string(p, "role"), string(run, "id"));
    let refs = db::field(p, "context_json")?;
    let mut lines = vec![
        setup::instructions(home)?,
        format!(
            "## Assigned execution\nRun {job} | participant {id} | role {role} | module {} | attempt deadline {} UTC (Unix seconds).",
            string(p, "module"),
            attempt["deadline"]
        ),
        format!(
            "Use run status {job} to inspect remaining limits. Use the Harness CLI for managed messages and transitions. Keep the supplied runtime identity. Use record read selectively on assigned references {refs}. Finish or stop native help before yielding."
        ),
        format!("## Brief\n{}", string(p, "prompt")),
    ];
    if let Some(owner) = p["parent_id"].as_str() {
        lines.push(format!(
            "Report to {owner}. Keep responsibility for your assigned outcome."
        ));
    }
    if let Some(last) = db::find(
        &conn,
        "SELECT id FROM attempts WHERE participant_id=? AND ended IS NOT NULL ORDER BY created DESC LIMIT 1",
        [id],
    )? {
        lines.push(format!("Continue from your checkpoint with run result {job} {id} --attempt {}. Check prior effects before repeating an action.",string(&last,"id")));
    }
    if let Some(correction) = db::find(
        &conn,
        "SELECT event,reason FROM decisions WHERE run_id=? AND target=? AND event IN ('retry','revise','request_changes') ORDER BY revision DESC LIMIT 1",
        [job, id],
    )? {
        let heading = if role == "coordinator" {
            "Integration correction"
        } else {
            "Owner follow-up"
        };
        lines.push(format!("## {heading}\n{}", string(&correction, "reason")));
    }
    if let Some(inputs) = profile["inputs"].as_object().filter(|m| !m.is_empty()) {
        lines.push(format!(
            "Read shared results via run result {job} ID. Available inputs {}",
            inputs.keys().cloned().collect::<Vec<_>>().join(", ")
        ));
    }
    let children = db::rows(
        &conn,
        "SELECT id,role,state FROM participants WHERE parent_id=? ORDER BY id LIMIT 24",
        [id],
    )?;
    if !children.is_empty() {
        lines.push(format!("Inspect your delegated results with run result, resolve failures and synthesize the answer. Use run revise for a correction, run retry for a justified retry and run dismiss only for a failed optional leaf. Each takes RUN_ID PARTICIPANT_ID --reason TEXT. Direct assignments {}",json!(children)));
    }
    if profile["read_only"] == true {
        lines.push("This assignment is read-only. Return evidence and leave application files and knowledge unchanged.".into());
    }
    if role == "helper" {
        lines.push("This leaf cannot delegate. Return your findings directly to the owner.".into());
    } else {
        lines.push("Use the orchestration skill for isolated work. Within this managed run use run spawn RUN_ID --provider HOST --model MODEL --effort EFFORT --reason WHY --text BRIEF. Add --lead for local ownership, --optional for supplementary investigation or --after ID for a specific completed input. Issue independent assignments together. Yield with a checkpoint after spawning, revising or retrying. The runtime returns control after the group settles.".into());
    }
    if matches!(role, "integration" | "coordinator") {
        let kind = string(run, "kind");
        if matches!(kind, "develop" | "review") {
            lines.push(std::fs::read_to_string(
                setup::package().join(format!("skills/orchestrate/references/{kind}.md")),
            )?);
        }
        let scope = db::rows(
            &conn,
            "SELECT id,role,state FROM participants WHERE run_id=? AND parent_id IS NULL AND (? OR module=?)",
            params![job, role == "integration", string(p, "module")],
        )?;
        lines.push(format!("Review configured results with run result. Record managed transitions via run decide {job} --event EVENT --reason-file FILE --revision N. Use --to for delegate or request_changes. Yield after delegation. Use accept only when the contract holds and fail when it cannot be met. Configured scope {}",json!(scope)));
    } else {
        lines.push("Return concise final evidence for the owner. Leave acceptance with the supervising owner.".into());
    }
    lines.push("Use message inbox, read and acknowledge relevant context. Return unresolved work before the deadline. A notice grants no additional authority.".into());
    Ok(lines.join("\n\n"))
}

pub const OUTPUT_LIMIT: u64 = 4 * 1024 * 1024;
#[derive(Default)]
pub struct Outcome {
    pub message: String,
    pending: Option<String>,
    pub usage: Option<Value>,
    pub session: Option<String>,
    pub overflow: bool,
}
impl Outcome {
    fn observe(&mut self, host: &str, event: &Value) {
        if !event["parent_tool_use_id"].is_null() {
            return;
        }
        let kind = string(event, "type");
        let native = match (host, kind) {
            ("codex", "thread.started") => event["thread_id"].as_str(),
            ("claude", "system") if event["subtype"] == "init" => event["session_id"].as_str(),
            ("claude", "result") => event["session_id"].as_str(),
            ("codex" | "claude", _) => None,
            (_, "session") => event["id"].as_str(),
            _ => None,
        };
        if self.session.is_none() {
            self.session = native
                .filter(|s| telemetry::is_identifier(s))
                .map(str::to_owned);
        }
        let result = match (host, kind) {
            ("codex", "item.completed")
                if event["item"]["type"] == "agent_message"
                    && event["item"]["phase"] != "commentary" =>
            {
                self.pending = event["item"]["text"].as_str().map(str::to_owned);
                None
            }
            ("codex", "turn.completed") => {
                self.message = self.pending.take().unwrap_or_default();
                None
            }
            ("claude", "result") => event["result"].as_str(),
            ("codex", _) => None,
            (_, "result") => event["text"].as_str(),
            _ => None,
        };
        if let Some(text) = result {
            self.message = text.to_owned();
        }
        if (host == "codex" && kind == "turn.completed") || (host != "codex" && kind == "result") {
            let mut usage = json!({});
            for key in [
                "input_tokens",
                "cached_input_tokens",
                "cache_creation_input_tokens",
                "cache_read_input_tokens",
                "output_tokens",
                "reasoning_output_tokens",
                "cost_usd",
            ] {
                if event["usage"][key].as_f64().is_some_and(|n| n >= 0.) {
                    usage[key] = event["usage"][key].clone();
                }
            }
            if event["total_cost_usd"].as_f64().is_some_and(|n| n >= 0.) {
                usage["cost_usd"] = event["total_cost_usd"].clone();
            }
            if usage != json!({}) {
                self.usage = Some(usage);
            }
        }
    }
}
/// Parse one envelope at a time. Only the final answer crosses the message boundary.
pub fn consume(host: &str, stream: impl Read, mut linked: impl FnMut(&str)) -> Result<Outcome> {
    let mut reader = BufReader::new(stream.take(OUTPUT_LIMIT + 1));
    let mut out = Outcome::default();
    let mut line = Vec::new();
    let mut size = 0;
    loop {
        line.clear();
        let n = reader.read_until(b'\n', &mut line)?;
        if n == 0 {
            break;
        }
        size += n;
        if size as u64 > OUTPUT_LIMIT {
            out.overflow = true;
            break;
        }
        if let Ok(event) = serde_json::from_slice(&line) {
            let first = out.session.is_none();
            out.observe(host, &event);
            if first && let Some(native) = &out.session {
                linked(native);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_finished_turn_delivers_an_answer() {
        let events =
            br#"{"type":"item.completed","item":{"type":"agent_message","text":"not yet final"}}
{"type":"turn.failed"}
"#;
        assert!(
            consume("codex", &events[..], |_| {})
                .unwrap()
                .message
                .is_empty()
        );
        let events = br#"{"type":"item.completed","item":{"type":"agent_message","text":"answer"}}
{"type":"item.completed","item":{"type":"agent_message","phase":"commentary","text":"progress"}}
{"type":"turn.completed","usage":{"input_tokens":2,"output_tokens":-3,"unknown":"private"}}
"#;
        let out = consume("codex", &events[..], |_| {}).unwrap();
        assert_eq!(out.message, "answer");
        assert_eq!(out.usage, Some(json!({"input_tokens":2})));
    }

    #[test]
    fn unrelated_events_and_malformed_lines_do_not_become_results() {
        let events = br#"unstructured provider diagnostics
{"type":"result","result":"nested","parent_tool_use_id":"tool","session_id":"nested"}
{"type":"item.completed","item":{"type":"agent_message","text":"other host"}}
{"type":"turn.completed","usage":{"input_tokens":50}}
"#;
        for host in ["claude", "third"] {
            let out = consume(host, &events[..], |_| panic!("unexpected session")).unwrap();
            assert!(out.message.is_empty() && out.usage.is_none());
        }
    }
}
