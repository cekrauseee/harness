//! Ownership and finite capacity. The delegating agent supplies all choices.
use crate::{
    Actor, Home, Input, context, db, fail, files,
    providers::{self, Selection},
    require, runs, string,
};
use anyhow::Result;
use rusqlite::{Connection, params};
use serde_json::{Value, json};

#[derive(clap::Args)]
pub struct Assignment {
    id: String,
    #[command(flatten)]
    selection: Selection,
    #[command(flatten)]
    input: Input,
    #[arg(long)]
    title: Option<String>,
    #[arg(long)]
    context: Vec<String>,
    #[arg(long)]
    after: Vec<String>,
    #[arg(long, conflicts_with = "optional")]
    lead: bool,
    #[arg(long)]
    optional: bool,
}
#[derive(clap::Args)]
pub struct FollowUp {
    id: String,
    participant: String,
    #[arg(long)]
    reason: String,
}
pub fn inputs(actor: Option<&Actor>) -> Result<Value> {
    match actor {
        Some(a) => Ok(db::field(&a.participant, "profile_json")?["inputs"].take()),
        None => Ok(Value::Null),
    }
}
pub fn visible(actor: Option<&Actor>, p: &Value, shared: &Value) -> bool {
    let Some(a) = actor else { return true };
    if p["id"] == a.id || p["parent_id"] == a.id {
        return true;
    }
    if !a.participant["parent_id"].is_null() {
        return shared.get(string(p, "id")).is_some();
    }
    p["parent_id"].is_null()
        && (a.participant["role"] == "integration" || p["module"] == a.participant["module"])
}
pub fn budget(conn: &Connection, run: &Value) -> Result<Value> {
    let limits = db::field(run, "limits_json")?;
    let id = string(run, "id");
    let used: u64 = conn.query_row("SELECT COUNT(*) FROM attempts WHERE run_id=?", [id], |r| {
        r.get(0)
    })?;
    let retries: u64 = conn.query_row(
        "SELECT COUNT(*) FROM decisions WHERE run_id=? AND event='retry'",
        [id],
        |r| r.get(0),
    )?;
    let maximum = limits["max_attempts"].as_u64().unwrap_or_default();
    let remaining = maximum.saturating_sub(used);
    let available = limits["max_retries"]
        .as_u64()
        .unwrap_or(maximum)
        .saturating_sub(retries);
    Ok(
        json!({"remaining_launches":remaining,"retries":retries,"remaining_retries":remaining.min(available),"remaining_seconds":(run["deadline"].as_f64().unwrap_or_default()-db::now()) as u64}),
    )
}
fn capacity(conn: &Connection, run: &Value, parent: &Value, retry: bool) -> Result<()> {
    let b = budget(conn, run)?;
    require(
        !retry || b["remaining_retries"] != 0,
        "budget_exhausted",
        "Retry limit reached.",
    )?;
    let pending:u64=conn.query_row("SELECT COUNT(*) FROM participants WHERE run_id=? AND (state IN ('ready','waiting') OR next_state='waiting')",[string(run,"id")],|r|r.get(0))?;
    let returning = !matches!(string(parent, "state"), "ready" | "waiting")
        && parent["next_state"] != "waiting";
    require(
        b["remaining_launches"].as_u64().unwrap_or_default() > pending + u64::from(returning),
        "budget_exhausted",
        "Preserve capacity for the owners to return. Keep this work local or return partial evidence.",
    )
}
fn owner(conn: &Connection, run: &str, who: &str, actor: Option<&Actor>) -> Result<Value> {
    require(
        actor.is_none_or(|a| a.id == who),
        "scope_denied",
        "Route this decision through the direct owner.",
    )?;
    let parent = db::participant(conn, run, who)?;
    require(
        parent["state"] != "accepted"
            && (parent["next_state"].is_null() || parent["next_state"] == "waiting")
            && (actor.is_none() || parent["state"] == "running"),
        "invalid_state",
        "The owner cannot delegate in its current state.",
    )?;
    Ok(parent)
}
fn record(
    conn: &Connection,
    parent: &Value,
    event: &str,
    target: &str,
    reason: &str,
) -> Result<()> {
    let id = string(parent, "run_id");
    let who = string(parent, "id");
    conn.execute(
        "UPDATE runs SET state='active',revision=revision+1 WHERE id=?",
        [id],
    )?;
    conn.execute("INSERT INTO decisions(run_id,participant_id,event,target,reason,created,revision) SELECT id,?,?,?,?,?,revision FROM runs WHERE id=?",params![who,event,target,reason,db::now(),id])?;
    if event != "dismiss" {
        let column = if parent["state"] == "running" {
            "next_state"
        } else {
            "state"
        };
        conn.execute(
            &format!("UPDATE participants SET {column}='waiting' WHERE id=?"),
            [who],
        )?;
    }
    Ok(())
}
pub fn spawn(home: &Home, actor: Option<&Actor>, a: Assignment) -> Result<Value> {
    let actor =
        actor.ok_or_else(|| fail("invalid_identity", "Delegation needs a managed owner."))?;
    actor.check_run(&a.id)?;
    require(
        actor.participant["role"] != "helper",
        "scope_denied",
        "A leaf cannot delegate.",
    )?;
    let prompt = a.input.read()?;
    require(
        prompt.chars().count() <= 16000,
        "invalid_prompt",
        "Provide a bounded brief.",
    )?;
    require(
        a.title
            .as_deref()
            .is_none_or(|t| (1..=160).contains(&t.trim().chars().count())),
        "invalid_title",
        "Use a short title.",
    )?;
    require(
        a.context.len() <= 24,
        "invalid_context",
        "Choose up to 24 records.",
    )?;
    for path in &a.context {
        require(
            context::record_path(home, path, Some(actor), false)?.is_file(),
            "not_found",
            "Missing context.",
        )?;
    }
    let _lock = files::lock(&home.root, &format!("credentials:{}", a.id))?;
    let conn = db::connect(home)?;
    let tx = db::transaction(&conn)?;
    let run = runs::active_run(&tx, &a.id)?;
    let parent = owner(&tx, &a.id, &actor.id, Some(actor))?;
    capacity(&tx, &run, &parent, false)?;
    let mut shared = json!({});
    for source in &a.after {
        let row=db::find(&tx,"SELECT a.id FROM attempts a JOIN participants p ON a.participant_id=p.id WHERE p.run_id=? AND p.parent_id=? AND p.id=? AND p.state='complete' AND a.state='complete' ORDER BY a.created DESC LIMIT 1",params![a.id,actor.id,source])?.ok_or_else(||fail("invalid_dependency","Share completed results of your own direct assignments."))?;
        shared[source] = row["id"].clone();
    }
    let role = if a.lead { "lead" } else { "helper" };
    let key = db::id(&format!("{}.{role}.", a.id));
    let secret = runs::token();
    let mut profile = a.selection.choice();
    providers::validate(
        &profile,
        &db::field(&run, "definition_json")?["managed_adapters"],
    )?;
    profile["seconds"] = db::field(&run, "limits_json")?["attempt_seconds"].clone();
    profile["read_only"] =
        json!(a.selection.read_only || db::field(&parent, "profile_json")?["read_only"] == true);
    profile["optional"] = json!(a.optional);
    profile["inputs"] = shared;
    profile["title"] = json!(a.title);
    tx.execute("INSERT INTO participants(id,run_id,module,role,profile_json,context_json,cwd,state,token_hash,prompt,parent_id) VALUES(?,?,?,?,?,?,?,'ready',?,?,?)",params![key,a.id,string(&parent,"module"),role,profile.to_string(),json!(a.context).to_string(),string(&parent,"cwd"),files::revision(secret.as_bytes()),prompt.trim(),actor.id])?;
    record(&tx, &parent, "spawn", &key, string(&profile, "reason"))?;
    let path = runs::directory(home, &a.id).join("credentials.json");
    let mut tokens = files::read_json(&path)?;
    tokens[&key] = json!(secret);
    files::write_json(&path, &tokens)?;
    tx.commit()?;
    Ok(json!({"run":a.id,"participant":key,"role":role,"budget":"shared"}))
}
pub fn follow_up(home: &Home, actor: Option<&Actor>, a: FollowUp, event: &str) -> Result<Value> {
    if let Some(actor) = actor {
        actor.check_run(&a.id)?;
    }
    require(
        (1..=16000).contains(&a.reason.trim().chars().count()),
        "invalid_reason",
        "Explain the follow-up.",
    )?;
    let conn = db::connect(home)?;
    let tx = db::transaction(&conn)?;
    let run = runs::active_run(&tx, &a.id)?;
    let child = db::participant(&tx, &a.id, &a.participant)?;
    let parent = owner(
        &tx,
        &a.id,
        child["parent_id"]
            .as_str()
            .ok_or_else(|| fail("not_found", "Choose a dynamic assignment."))?,
        actor,
    )?;
    if actor.is_none() {
        require(
            parent["parent_id"].is_null() && (event == "retry" || run["kind"] == "task"),
            "scope_denied",
            "Route nested corrections through the lead.",
        )?;
        require(
            parent["state"] != "running" && run["state"] == "waiting",
            "in_use",
            "Wait for the owner to yield.",
        )?;
    }
    require(
        if event == "revise" {
            child["state"] == "complete"
        } else {
            matches!(string(&child, "state"), "failed" | "interrupted")
        },
        "invalid_state",
        "Review the assignment state first.",
    )?;
    require(
        !db::exists(
            &tx,
            "SELECT 1 FROM attempts WHERE participant_id=? AND state IN ('reserved','running','ambiguous')",
            [&a.participant],
        )?,
        "recovery_required",
        "Inspect process cleanup first.",
    )?;
    let state = if event == "dismiss" {
        require(
            actor.is_some() && db::field(&child, "profile_json")?["optional"] == true,
            "scope_denied",
            "Only a direct owner can dismiss a failed optional investigation.",
        )?;
        "dismissed"
    } else {
        capacity(&tx, &run, &parent, event == "retry")?;
        "ready"
    };
    tx.execute(
        "UPDATE participants SET state=?,next_state=NULL WHERE id=?",
        params![state, a.participant],
    )?;
    record(&tx, &parent, event, &a.participant, &a.reason)?;
    tx.commit()?;
    Ok(json!({"run":a.id,"participant":a.participant,"state":state,"budget":"original"}))
}
pub fn settled(db: &Connection, owner: &str) -> Result<bool> {
    Ok(!db::exists(
        db,
        "SELECT 1 FROM participants WHERE parent_id=? AND state NOT IN ('complete','dismissed')",
        [owner],
    )?)
}
pub fn recipient(conn: &Connection, p: &Value) -> Result<String> {
    if let Some(owner) = p["parent_id"].as_str() {
        return Ok(owner.into());
    }
    let role = string(p, "role");
    let owner = match role {
        "worker" => db::find(
            conn,
            "SELECT id FROM participants WHERE run_id=? AND module=? AND role='coordinator'",
            [string(p, "run_id"), string(p, "module")],
        )?,
        "coordinator" => db::find(
            conn,
            "SELECT id FROM participants WHERE run_id=? AND role='integration'",
            [string(p, "run_id")],
        )?,
        _ => None,
    };
    Ok(owner.map_or_else(|| "operator".into(), |o| string(&o, "id").into()))
}
pub fn wake(conn: &Connection, owner: &str) -> Result<()> {
    if owner != "operator"
        && !db::exists(
            conn,
            "SELECT 1 FROM participants p JOIN participants o ON o.run_id=p.run_id WHERE o.id=? AND p.state IN ('ready','running','waiting') AND (p.parent_id=o.id OR (o.role='coordinator' AND p.module=o.module AND p.role='worker'))",
            [owner],
        )?
    {
        conn.execute(
            "UPDATE participants SET state='ready' WHERE id=? AND state='waiting'",
            [owner],
        )?;
        conn.execute("UPDATE participants SET next_state='ready' WHERE id=? AND state='running' AND next_state='waiting'",[owner])?;
    }
    Ok(())
}
