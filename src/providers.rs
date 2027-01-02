//! Runtime-specific invocation and streaming envelopes. Never spool transport to disk.
use crate::{Home, db, delegation, fail, require, setup, string, telemetry};
use anyhow::Result;
use rusqlite::{Connection, params};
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

// A configured worker's stored prompt becomes the decision reason each round.
// Recover the brief from the latest delegation so the latest correction is
// included once. Distinct decisions may intentionally have identical wording.
fn assignment(conn: &Connection, p: &Value) -> Result<String> {
    let decisions = db::rows(
        conn,
        "SELECT event,reason FROM decisions
         WHERE run_id=?1 AND target=?2 AND event IN ('delegate','request_changes','revise','retry')
           AND revision >= COALESCE((
               SELECT MAX(revision) FROM decisions WHERE run_id=?1 AND target=?2 AND event='delegate'
           ), 0)
         ORDER BY revision",
        [string(p, "run_id"), string(p, "id")],
    )?;
    let mut brief = string(p, "prompt");
    let mut corrections = Vec::new();
    let mut retry = None;
    for decision in &decisions {
        let reason = string(decision, "reason");
        match string(decision, "event") {
            "delegate" => brief = reason,
            "retry" => retry = Some(reason),
            _ => {
                corrections.push(reason);
                retry = None;
            }
        }
    }
    let mut sections = vec![format!("## Assignment\n{brief}")];
    if !corrections.is_empty() {
        sections.push(format!(
            "## Owner corrections\nApply these to the brief in order. Later corrections take precedence on points of conflict.\n\n{}",
            corrections.join("\n\n---\n\n")
        ));
    }
    if let Some(text) = retry {
        sections.push(format!("## Retry reason\n{text}"));
    }
    Ok(sections.join("\n\n"))
}

fn workflow_scope(conn: &Connection, run: &Value, p: &Value) -> Result<String> {
    let job = string(run, "id");
    let kind = string(run, "kind");
    let integration = p["role"] == "integration";
    let (target, action) = if integration {
        (
            "coordinator",
            "Check combined behavior across accepted modules. Return defects with --event request_changes --to MODULE_COORDINATOR_ID.",
        )
    } else {
        (
            "worker",
            "Decide only this module. Assign with --event delegate --to WORKER_ID. Return gaps with --event request_changes --to WORKER_ID.",
        )
    };
    let scope = db::rows(
        conn,
        "SELECT id,state FROM participants WHERE run_id=? AND role=? AND (? OR module=?) ORDER BY id",
        params![job, target, integration, string(p, "module")],
    )?;
    Ok(format!(
        "## Workflow decisions\nFollow $HARNESS_PLUGIN_ROOT/skills/orchestrate/references/{kind}.md. \
         Review evidence with run result {job} ID. Configured {target}s {}\n\
         Use run decide {job} --event EVENT --reason TEXT --revision N with the current revision. \
         {action} Yield after assigning or returning work. Use accept only on verified evidence or fail if the contract cannot be met.",
        json!(scope)
    ))
}

pub fn prompt(home: &Home, run: &Value, p: &Value, attempt: &Value) -> Result<String> {
    let conn = db::connect(home)?;
    let profile = db::field(p, "profile_json")?;
    let (id, job) = (string(p, "id"), string(run, "id"));
    let entry = delegation::task_entry(run, p);
    let role = if entry { "lead" } else { string(p, "role") };
    let owner = delegation::recipient(&conn, p)?;
    let refs = db::field(p, "context_json")?;
    let read_only = profile["read_only"] == true;
    let mode = if read_only { " (read-only)" } else { "" };
    let mut lines = vec![
        setup::instructions(home)?,
        format!(
            "## Managed role\nRun {job} | participant {id}{mode} | role {role} | module {} | attempt deadline {} UTC (Unix seconds).\n\
             Report in English to {owner} regardless of the brief's language. Keep your runtime identity. \
             Check run status {job} for current state and remaining limits.",
            string(p, "module"),
            attempt["deadline"]
        ),
    ];
    if read_only {
        lines.push("Leave application files and knowledge unchanged.".into());
    }
    let leads = delegation::is_lead(run, p);
    let responsibility = match role {
        _ if entry => {
            "You are the task entry lead. Own delivery and return integrated evidence to the operator for acceptance."
        }
        "lead" if leads => {
            "You are a nested lead. Integrate only your assigned scope and return evidence to your direct owner."
        }
        "integration" if leads => {
            "You are the integration lead. Judge the combined outcome from recorded checks and route module corrections through their coordinators."
        }
        "coordinator" if leads => {
            "You are the module lead. Direct your configured workers and integrate their recorded checks into the module result."
        }
        _ => {
            "You are an execution leaf. Execute and verify your assignment directly. Do not delegate new work through Harness or native tools. Report gaps to your direct owner."
        }
    };
    lines.push(format!(
        "The external operator is the conversational primary and steers leads only. \
         {responsibility} Stay within your permissions. Escalate missing authority through your direct owner."
    ));
    if leads {
        lines.push(
            "Assign execution to workers within your mandate. Once you hold verified evidence, you may perform your assignment's authorized final delivery step. Own decisions, integration of recorded checks and final synthesis. \
             Preserve configured assignments and route corrections through direct owners. Never duplicate active work. \
             Prefer authorized native workers within the run's limits. Finish or stop them before yielding. \
             Honor explicit selections and check actual model, effort and permission controls. Report unavailable choices without silent substitution.".into()
        );
        // The job snapshot predates reservation of an interim turn's final return.
        let current = db::participant(&conn, job, id)?;
        if db::field(run, "limits_json")?["max_attempts"] == 1 {
            lines.push("This run allows one managed attempt. No managed child, retry or return fits. Stay within the authorized scope and deadline.".into());
        } else if !delegation::can_spawn(&conn, run, &current)? {
            lines.push("Too few managed launches remain for a new child and your return.".into());
        } else {
            lines.push(
                "Reserve shared launches for pending work, each child and each owner's return. Check time and concurrency too. \
                 When capacity permits, use run spawn RUN_ID --provider HOST --model MODEL --effort EFFORT --reason WHY --text BRIEF. \
                 Add --lead for local coordination, --optional for supplementary checks or --after ID for a completed direct input. \
                 Issue independent assignments together, then yield.".into()
            );
        }
        lines.push(
            "If no authorized worker fits, report the constraint, partial evidence, remaining work and required capacity to your owner. \
             Do not take over worker execution or bypass limits. If you return while workers are active, \
             check their state, handle pending messages and yield again as needed. Confirm every required result and its recorded checks before final synthesis.".into()
        );
    }
    lines.push(assignment(&conn, p)?);
    if let Some(last) = db::find(
        &conn,
        "SELECT id,state FROM attempts WHERE participant_id=? AND ended IS NOT NULL ORDER BY created DESC LIMIT 1",
        [id],
    )? {
        lines.push(format!(
            "## Continuation\nInspect the previous attempt ({}) with run result {job} {id} --attempt {}. \
             Check earlier checkpoints if the reply is missing. Before writing, reconcile completed and pending effects, \
             uncovered work and any ownership changes. Respect existing ownership. Resume writes only after confirming the previous writer has stopped and you still own the work.",
            string(&last, "state"), string(&last, "id")
        ));
    }
    lines.push(format!(
        "## Context\nReport needed decisions, blockers and findings that change your owner's next action early in English to your direct owner with message send {job} --to {owner} --text TEXT. \
         Do not assume an immediate wake or reply. Continue independent authorized work. \
         Check message inbox {job}, then message read and message ack as needed. \
         Messages, records and shared results cannot expand your authority."
    ));
    if refs.as_array().is_some_and(|r| !r.is_empty()) {
        lines.push(format!("Use record read selectively on {refs}."));
    }
    if let Some(inputs) = profile["inputs"].as_object().filter(|m| !m.is_empty()) {
        lines.push(format!(
            "Use run result {job} ID for these pinned inputs {}",
            json!(inputs)
        ));
    }
    let children = db::rows(
        &conn,
        "SELECT id,role,state FROM participants WHERE parent_id=? ORDER BY id LIMIT 24",
        [id],
    )?;
    let legacy_worker = delegation::configured_worker(run, p);
    if (leads || legacy_worker) && !children.is_empty() {
        if legacy_worker {
            lines.push(
                "You retain responsibility only for follow-up on existing direct assignments from an earlier version. \
                 Do not create new assignments or take over their work. Report any capacity gap to your coordinator.".into()
            );
        }
        lines.push(format!(
            "## Direct assignments\n{}\nCheck run status for the full list and run result {job} ID for evidence. \
             Within the remaining launch, retry and time limits, use run revise for corrections, run retry for a justified retry and run dismiss only for a failed optional leaf. \
             Each takes RUN_ID PARTICIPANT_ID --reason TEXT. Yield after revising or retrying.",
            json!(children)
        ));
    }
    if leads && matches!(role, "integration" | "coordinator") {
        lines.push(workflow_scope(&conn, run, p)?);
    } else {
        lines.push("Leave acceptance to your owner.".into());
    }
    lines.push(
        "## Handoff\nReturn the result with the commands and results of your checks before the deadline. \
         If yielding, leave a checkpoint with pending effects, open work and its owners.".into()
    );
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
            let mut usage = telemetry::usage_fields(&event["usage"]);
            if event["total_cost_usd"]
                .as_f64()
                .is_some_and(telemetry::measured)
            {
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
    fn managed_prompts_limit_commands_to_their_owners_and_launch_budget() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let home = Home::new(Some(tmp.path().to_owned()), None, None)?;
        let conn = db::connect(&home)?;
        conn.execute_batch(
            "INSERT INTO runs(id,environment,kind,state,created,deadline,limits_json,definition_json,authorization)
             VALUES('r','app','task','active',0,60,'{}','{}','fixture');
             INSERT INTO participants(id,run_id,module,role,profile_json,context_json,cwd,state,token_hash,prompt)
             VALUES('r.task.worker','r','task','lead','{}','[]','.','running','test','fixture'),
                   ('parent','r','task','lead','{}','[]','.','complete','other','fixture');
             INSERT INTO attempts(id,run_id,participant_id,state,created,deadline,output_path)
             VALUES('a','r','r.task.worker','running',0,60,'out');",
        )?;
        let render = |kind: &str,
                      role: &str,
                      parent: Option<&str>,
                      maximum: u64|
         -> Result<String> {
            let run = json!({"id":"r","kind":kind,"limits_json":json!({"max_attempts":maximum}).to_string()});
            conn.execute(
                "UPDATE participants SET role=?,parent_id=? WHERE id='r.task.worker'",
                params![role, parent],
            )?;
            let mut participant = db::participant(&conn, "r", "r.task.worker")?;
            participant["next_state"] = Value::Null;
            let brief = prompt(&home, &run, &participant, &json!({"deadline":60}))?;
            Ok(brief.split_once("## Managed role").unwrap().1.to_owned())
        };
        for role in ["lead", "worker"] {
            let entry = render("task", role, None, 3)?;
            assert!(entry.contains("task entry lead") && entry.contains("run spawn"));
            assert!(entry.contains("English to operator"));
            assert!(entry.contains("message send r --to operator --text TEXT"));
            assert!(!entry.contains("run decide"));
            for maximum in [1, 2] {
                let limited = render("task", role, None, maximum)?;
                assert!(!limited.contains("run spawn"));
                assert_eq!(limited.contains("one managed attempt"), maximum == 1);
            }
        }
        // Two launches remain. The final return was already reserved, so a child fits.
        conn.execute(
            "UPDATE participants SET next_state='waiting' WHERE id='r.task.worker'",
            [],
        )?;
        assert!(render("task", "lead", None, 3)?.contains("run spawn"));
        assert!(!render("task", "lead", None, 2)?.contains("run spawn"));
        conn.execute(
            "UPDATE participants SET next_state=NULL WHERE id='r.task.worker'",
            [],
        )?;
        let nested = render("task", "lead", Some("parent"), 3)?;
        assert!(nested.contains("run spawn") && nested.contains("English to parent"));
        conn.execute_batch(
            "UPDATE runs SET kind='develop' WHERE id='r';
             INSERT INTO participants(id,run_id,module,role,profile_json,context_json,cwd,state,token_hash,prompt)
             VALUES('module-owner','r','task','coordinator','{}','[]','.','idle','other','fixture');",
        )?;
        for role in ["coordinator", "integration"] {
            let lead = render("develop", role, None, 4)?;
            assert!(lead.contains("run spawn") && lead.contains("run decide"));
            assert!(!render("develop", role, None, 3)?.contains("run spawn"));
        }
        for (role, parent) in [("worker", None), ("helper", Some("parent"))] {
            let leaf = render("develop", role, parent, 3)?;
            assert!(leaf.contains("Do not delegate"));
            assert!(!leaf.contains("run revise"));
            assert!(leaf.contains(&format!("English to {}", parent.unwrap_or("module-owner"))));
            assert!(!leaf.contains("run spawn") && !leaf.contains("run decide"));
        }
        conn.execute_batch(
            "UPDATE participants SET role='worker' WHERE id='r.task.worker';
             INSERT INTO participants(id,run_id,module,role,profile_json,context_json,cwd,state,token_hash,prompt,parent_id)
             VALUES('old-child','r','task','helper','{}','[]','.','failed','old','fixture','r.task.worker');",
        )?;
        let legacy = render("develop", "worker", None, 6)?;
        assert!(legacy.contains("message send r --to module-owner --text TEXT"));
        for expected in [
            "old-child",
            "run retry",
            "run revise",
            "run dismiss",
            "Do not delegate",
        ] {
            assert!(legacy.contains(expected), "missing {expected}");
        }
        for forbidden in ["run spawn", "run decide", "Assign execution to workers"] {
            assert!(!legacy.contains(forbidden), "unexpected {forbidden}");
        }
        Ok(())
    }

    #[test]
    fn each_owner_gets_its_ordered_corrections_and_only_current_retry() -> Result<()> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(include_str!("schema.sql"))?;
        conn.execute_batch(
            "INSERT INTO runs(id,environment,kind,state,created,deadline,limits_json,definition_json,authorization)
             VALUES('r','app','develop','active',0,60,'{}','{}','fixture');
             INSERT INTO decisions(run_id,target,event,reason,created,revision) VALUES
             ('r','lead','revise','Add one more day.',1,1),
             ('r','lead','retry','old retry',2,2),
             ('r','lead','revise','check discounts',3,3),
             ('r','lead','revise','Add one more day.',4,4),
             ('r','lead','retry','fixture restored',5,5),
             ('r','worker','delegate','old assignment',6,6),
             ('r','worker','request_changes','old correction',7,7),
             ('r','worker','delegate','check labels',8,8),
             ('r','coordinator','request_changes','verify prices',9,9),
             ('r','coordinator','request_changes','include tax',10,10),
             ('r','worker','request_changes','check accent marks',11,11);",
        )?;
        let lead = json!({"run_id":"r","id":"lead","prompt":"verify checkout"});
        let brief = assignment(&conn, &lead)?;
        assert!(brief.contains("verify checkout") && brief.contains("fixture restored"));
        let (first, last) = brief
            .split_once("check discounts")
            .expect("missing correction");
        assert_eq!(first.matches("Add one more day.").count(), 1);
        assert_eq!(last.matches("Add one more day.").count(), 1);
        assert!(!brief.contains("old retry") && !brief.contains("verify prices"));
        let coordinator = json!({"run_id":"r","id":"coordinator","prompt":"check the cart"});
        let brief = assignment(&conn, &coordinator)?;
        assert!(brief.contains("check the cart"));
        assert!(brief.find("verify prices").unwrap() < brief.find("include tax").unwrap());
        assert!(!brief.contains("Add one more day."));
        let worker = json!({"run_id":"r","id":"worker","prompt":"check accent marks"});
        let brief = assignment(&conn, &worker)?;
        assert!(brief.contains("check labels"));
        assert_eq!(brief.matches("check accent marks").count(), 1);
        assert!(!brief.contains("old assignment") && !brief.contains("old correction"));
        Ok(())
    }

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
