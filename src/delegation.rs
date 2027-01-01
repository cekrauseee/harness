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
pub fn task_entry(run: &Value, p: &Value) -> bool {
    // Existing task entries retain their original worker role and stable ID.
    run["kind"] == "task"
        && p["parent_id"].is_null()
        && matches!(string(p, "role"), "lead" | "worker")
}
pub fn configured_worker(run: &Value, p: &Value) -> bool {
    run["kind"] != "task" && p["parent_id"].is_null() && p["role"] == "worker"
}
pub fn is_lead(run: &Value, p: &Value) -> bool {
    if !p["parent_id"].is_null() {
        return p["role"] == "lead";
    }
    task_entry(run, p)
        || (run["kind"] != "task" && matches!(string(p, "role"), "coordinator" | "integration"))
}
pub(crate) fn can_spawn(conn: &Connection, run: &Value, parent: &Value) -> Result<bool> {
    let remaining = budget(conn, run)?["remaining_launches"]
        .as_u64()
        .unwrap_or_default();
    let pending = pending_after(conn, string(run, "id"), Some(string(parent, "id")))?;
    Ok(remaining > pending)
}

fn capacity(conn: &Connection, run: &Value, parent: &Value, retry: bool) -> Result<()> {
    require(
        !retry || budget(conn, run)?["remaining_retries"] != 0,
        "budget_exhausted",
        "Retry limit reached.",
    )?;
    require(
        can_spawn(conn, run, parent)?,
        "budget_exhausted",
        "Preserve capacity for the owners to return. Report the gap and the capacity you need to your owner.",
    )
}
fn assignment_owner(
    conn: &Connection,
    run: &Value,
    actor: &Actor,
    child: Option<&Value>,
) -> Result<Value> {
    let parent = db::participant(conn, string(run, "id"), &actor.id)?;
    if let Some(child) = child {
        require(
            child["parent_id"] == actor.id,
            "scope_denied",
            "Route this decision through the direct owner.",
        )?;
    }
    // Older workflows allowed workers to spawn. Only their persisted
    // assignments can be serviced, never a new delegation.
    require(
        is_lead(run, &parent) || (child.is_some() && configured_worker(run, &parent)),
        "scope_denied",
        "A leaf cannot delegate.",
    )?;
    // The last child may have finished during this turn. A new assignment
    // reuses that ready return and puts it back into waiting in record().
    require(
        parent["state"] == "running"
            && (parent["next_state"].is_null()
                || matches!(string(&parent, "next_state"), "waiting" | "ready")),
        "invalid_state",
        "The owner cannot delegate in its current state.",
    )?;
    Ok(parent)
}
fn record(
    conn: &Connection,
    id: &str,
    parent: Option<&Value>,
    event: &str,
    target: &str,
    reason: &str,
) -> Result<()> {
    let who = parent.map(|p| string(p, "id"));
    conn.execute(
        "UPDATE runs SET state='active',revision=revision+1 WHERE id=?",
        [id],
    )?;
    conn.execute("INSERT INTO decisions(run_id,participant_id,event,target,reason,created,revision) SELECT id,?,?,?,?,?,revision FROM runs WHERE id=?",params![who,event,target,reason,db::now(),id])?;
    if let Some(who) = who
        && event != "dismiss"
    {
        conn.execute(
            "UPDATE participants SET next_state='waiting' WHERE id=?",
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
        is_lead(&actor.run, &actor.participant),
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
    let parent = assignment_owner(&tx, &run, actor, None)?;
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
    record(
        &tx,
        &a.id,
        Some(&parent),
        "spawn",
        &key,
        string(&profile, "reason"),
    )?;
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
    let parent = if let Some(actor) = actor {
        Some(assignment_owner(&tx, &run, actor, Some(&child))?)
    } else {
        require(
            event != "dismiss" && child["parent_id"].is_null() && is_lead(&run, &child),
            "scope_denied",
            "Route corrections through a top-level lead.",
        )?;
        require(
            child["state"] != "running" && run["state"] == "waiting",
            "in_use",
            "Wait for the lead to yield.",
        )?;
        None
    };
    require(
        if event == "revise" {
            child["state"] == "complete" || (parent.is_none() && child["state"] == "waiting")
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
        if let Some(parent) = &parent {
            capacity(&tx, &run, parent, event == "retry")?;
        }
        "ready"
    };
    tx.execute(
        "UPDATE participants SET state=?,next_state=NULL WHERE id=?",
        params![state, a.participant],
    )?;
    if parent.is_none() {
        // Count the lead once, including when it already had a return reserved.
        let b = budget(&tx, &run)?;
        require(
            event != "retry" || b["remaining_retries"] != 0,
            "budget_exhausted",
            "Retry limit reached.",
        )?;
        require(
            b["remaining_launches"].as_u64().unwrap_or_default() >= pending_launches(&tx, &a.id)?,
            "budget_exhausted",
            "Preserve capacity for the owners to return.",
        )?;
    }
    record(
        &tx,
        &a.id,
        parent.as_ref(),
        event,
        &a.participant,
        &a.reason,
    )?;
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
    if owner != "operator" && !live_children(conn, owner)? {
        conn.execute(
            "UPDATE participants SET state='ready' WHERE id=? AND state='waiting'",
            [owner],
        )?;
        conn.execute("UPDATE participants SET next_state='ready' WHERE id=? AND state='running' AND next_state='waiting'",[owner])?;
    }
    Ok(())
}

pub fn live_children(conn: &Connection, owner: &str) -> Result<bool> {
    db::exists(
        conn,
        "SELECT 1 FROM participants p JOIN participants o ON o.run_id=p.run_id
         WHERE o.id=? AND p.state IN ('ready','running','waiting')
           AND (p.parent_id=o.id OR (o.role='coordinator' AND p.module=o.module AND p.role='worker'))",
        [owner],
    )
}

pub fn pending_launches(conn: &Connection, id: &str) -> Result<u64> {
    pending_after(conn, id, None)
}

fn pending_after(conn: &Connection, id: &str, spawning_owner: Option<&str>) -> Result<u64> {
    // Reserve one turn per scheduled participant, including the prospective
    // owner's return. Required assignments each need a launch and share
    // one coordinator return per module. A running coordinator can reuse
    // its pending return only if it can assign those workers this turn.
    Ok(conn.query_row(
        "WITH required_workers AS (
            SELECT p.id,p.module FROM participants p JOIN runs r ON r.id=p.run_id
            WHERE p.run_id=?1 AND r.kind!='task' AND p.role='worker' AND p.parent_id IS NULL
              AND (p.state='idle' OR (p.state IN ('failed','interrupted')
                   AND p.rounds < json_extract(r.limits_json,'$.max_rounds')))
         )
         SELECT COUNT(*) FROM (
            SELECT id FROM participants WHERE run_id=?1 AND (
                id=?2 OR state IN ('ready','waiting') OR next_state IN ('ready','waiting')
                OR (role IN ('coordinator','integration') AND (state IN ('idle','blocked') OR next_state='blocked'))
            )
            UNION ALL
            SELECT id FROM required_workers
            UNION ALL
            SELECT c.id FROM participants c WHERE c.run_id=?1 AND c.role='coordinator'
              AND c.module IN (SELECT module FROM required_workers) AND (
                c.state!='running' OR c.next_state IS NULL OR c.id=?2
                OR EXISTS (SELECT 1 FROM participants d WHERE d.parent_id=c.id AND d.state NOT IN ('complete','dismissed'))
            )
         )",
        params![id, spawning_owner],
        |r| r.get(0),
    )?)
}
